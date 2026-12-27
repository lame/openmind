import {
  currentWorker,
  ensureBucket,
  putSecrets,
  resolveAccount,
  type WorkerRef,
  type WorkerNow,
} from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import { loadRelease } from '../release-source.ts';
import type { Release } from '../release.ts';
import { makeRootSecret, makeSetupCode } from '../secrets.ts';
import { httpBase, setUpAddress, type Hosted as HostedType } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { addressFor, notOpenmind, workerRef } from './common.ts';
import { deployRelease } from './deploy-release.ts';

/** Options of create. */
export interface CreateOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly domain: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
}

interface Deployed {
  readonly address: string;
  readonly otherRelease: string | null;
}

interface CreateContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly release: Release;
  readonly bucket: string;
  readonly domain: string | undefined;
}

interface FinishContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly address: string;
  readonly otherRelease: string | null;
}

function dayOf(world: World): string {
  return new Date(world.now()).toISOString().slice(0, 10);
}

function printRecoverySheet(world: World, address: string, rootSecret: string): void {
  world.say('--- Recovery sheet: keep this somewhere safe ---');
  world.say(`Address: ${httpBase(address)}`);
  world.say(`Root secret: ${rootSecret}`);
  world.say(`Day: ${dayOf(world)}`);
  world.say('Without this root secret, no backup opens. Keep it somewhere safe.');
  world.say('--- End of recovery sheet ---');
}

function hostedFor(
  bucket: string,
  domain: string | undefined,
  existing: HostedType | null,
): HostedType {
  const previous = existing?.previous ?? null;
  if (domain !== undefined) {
    return { address: domain, domain, bucket, previous };
  }
  if (existing !== null && existing.domain !== null) {
    return { address: existing.domain, domain: existing.domain, bucket, previous };
  }
  return { address: existing?.address ?? '', domain: null, bucket, previous };
}

async function deployKnowingAddress(
  world: World,
  ref: WorkerRef,
  release: Release,
  hosted: HostedType,
): Promise<{ readonly address: string; readonly hosted: HostedType }> {
  const ran = await deployRelease(world, ref, release, hosted);
  if (hosted.domain !== null) {
    return { address: hosted.address, hosted };
  }
  if (hosted.address !== '') {
    return { address: hosted.address, hosted };
  }
  const target = ran.deployed_to[0];
  if (target === undefined || target === '') {
    throw new Stopped(
      'Cloudflare did not say the address of the new Worker. Run npx openmind-host create again to finish it.',
    );
  }
  const second: HostedType = { ...hosted, address: target };
  await deployRelease(world, ref, release, second);
  return { address: target, hosted: second };
}

function otherReleaseOf(now: WorkerNow, version: string): string | null {
  if (now.kind !== 'openmind' || now.release === version) {
    return null;
  }
  return now.release ?? 'an unknown release';
}

function needsDeploy(now: WorkerNow, version: string, domain: string | undefined): boolean {
  if (now.kind === 'none') {
    return true;
  }
  if (now.kind !== 'openmind' || now.release !== version) {
    return false;
  }
  if (domain !== undefined && now.hosted.domain !== domain) {
    return true;
  }
  return now.hosted.address === '' && now.hosted.domain === null;
}

async function deployOf(ctx: CreateContext, now: WorkerNow): Promise<Deployed> {
  const version = ctx.release.manifest.version;
  if (now.kind === 'foreign') {
    throw notOpenmind(ctx.ref.name);
  }
  if (now.kind === 'openmind' && now.release !== version) {
    return {
      address: addressFor(now.hosted, ctx.domain),
      otherRelease: otherReleaseOf(now, version),
    };
  }
  if (now.kind === 'openmind' && !needsDeploy(now, version, ctx.domain)) {
    return { address: addressFor(now.hosted, ctx.domain), otherRelease: null };
  }
  const existing = now.kind === 'openmind' ? now.hosted : null;
  const hosted = hostedFor(ctx.bucket, ctx.domain, existing);
  const done = await deployKnowingAddress(ctx.world, ctx.ref, ctx.release, hosted);
  return { address: done.address, otherRelease: null };
}

async function finishCreate(ctx: FinishContext, door: Door): Promise<void> {
  const state: InstanceState = await door.state();
  if (state.is_set_up && !state.has_root_key) {
    throw new Stopped(
      'This instance already has data, and only its old root secret opens that data. Put ROOT_SECRET back from your recovery sheet in the Cloudflare dashboard under the Worker settings, then run the command again. Never make a new root secret for an instance with data.',
    );
  }
  if (!state.is_set_up && !state.has_root_key) {
    const root = makeRootSecret(ctx.world);
    printRecoverySheet(ctx.world, ctx.address, root);
    await putSecrets(ctx.world, ctx.ref, { ROOT_SECRET: root });
  }
  if (ctx.otherRelease !== null) {
    ctx.world.say(
      `Release ${ctx.otherRelease} is already running here, so this did not deploy anything. Run npx openmind-host upgrade to change it.`,
    );
  }
  if (state.is_set_up) {
    ctx.world.say(
      'This instance is already set up. Run npx openmind-host upgrade to install a newer release.',
    );
    return;
  }
  const code = makeSetupCode(ctx.world);
  await putSecrets(ctx.world, ctx.ref, { SETUP_CODE: code });
  ctx.world.say(`Finish the set-up at ${setUpAddress(ctx.address)}`);
  ctx.world.say(`Your set-up code is: ${code}`);
}

/** Installs an Openmind, or finishes what an earlier run did not. */
export async function create(world: World, options: CreateOptions): Promise<number> {
  const release = await loadRelease(world, { release: options.release, trust: options.trust });
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const bucket = `${options.name}-files`;
  await ensureBucket(world, ref, bucket);
  const now = await currentWorker(world, ref);
  const deployed = await deployOf({ world, ref, release, bucket, domain: options.domain }, now);
  const finish: FinishContext = {
    world,
    ref,
    address: deployed.address,
    otherRelease: deployed.otherRelease,
  };
  await withDoor(
    world,
    { name: ref.name, account: ref.account, address: deployed.address },
    async (door) => {
      await finishCreate(finish, door);
    },
  );
  return 0;
}
