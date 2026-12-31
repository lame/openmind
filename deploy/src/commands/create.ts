import {
  currentWorker,
  ensureBucket,
  putSecrets,
  resolveAccount,
  type WorkerNow,
  type WorkerRef,
} from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import { loadRelease, loadVersion, releaseFile } from '../release-source.ts';
import type { Release } from '../release.ts';
import { isRootSecret, makeRootSecret, makeSetupCode } from '../secrets.ts';
import { httpBase, setUpAddress, type Hosted } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { notOpenmind, stateNow, workerRef, type OpenmindNow } from './common.ts';
import { deployRelease } from './deploy-release.ts';

/** A new address needs a certificate before it answers. */
const FIRST_ANSWER_MS = 300_000;
const SECRETS_MS = 60_000;

/** Options of create. */
export interface CreateOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly domain: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
  /** A file with the root secret of an earlier instance, to open its backups. */
  readonly root_secret: string | undefined;
}

interface CreateContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly options: CreateOptions;
  /** The file of --release, already checked. */
  readonly given: Release | null;
  /** The root secret of --root-secret, already checked. */
  readonly root: string | null;
}

interface Installed {
  readonly hosted: Hosted;
  readonly release: string;
  readonly was_deployed: boolean;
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

/** Deploys once more when only the first deploy tells the address. */
async function deployKnowingAddress(
  ctx: CreateContext,
  release: Release,
  hosted: Hosted,
): Promise<Installed> {
  const { world, ref } = ctx;
  const { version } = release.manifest;
  const ran = await deployRelease(world, ref, release, hosted);
  if (hosted.address !== '') {
    return { hosted, release: version, was_deployed: true };
  }
  const address = ran.deployed_to[0] ?? '';
  if (address === '') {
    throw new Stopped(
      'Cloudflare did not say the address of the new Worker. Run npx openmind-host create again to finish it.',
    );
  }
  const known = { ...hosted, address };
  await deployRelease(world, ref, release, known);
  return { hosted: known, release: version, was_deployed: true };
}

/** The release that runs, to install it once more. A newer one needs a backup first: upgrade. */
async function sameRelease(ctx: CreateContext, version: string | null): Promise<Release> {
  if (version === null) {
    throw new Stopped(
      'The running release did not say its version, so it cannot be installed again. Run npx openmind-host doctor.',
    );
  }
  if (ctx.given === null) {
    return await loadVersion(ctx.world, version, ctx.options.trust);
  }
  const given = ctx.given.manifest.version;
  if (given !== version) {
    throw new Stopped(
      `Release ${version} runs here and has to be installed again, but the file holds release ${given}. Give the file of release ${version}, or leave --release away.`,
    );
  }
  return ctx.given;
}

function withDomain(world: World, hosted: Hosted, domain: string | undefined): Hosted {
  if (domain === undefined || domain === hosted.domain) {
    return hosted.domain === null ? hosted : { ...hosted, address: hosted.domain };
  }
  if (hosted.previous !== null) {
    world.say(
      `The address becomes ${domain}. Release ${hosted.previous.release} only knows the old address, so you cannot go back to it any more.`,
    );
  }
  return { ...hosted, address: domain, domain, previous: null };
}

async function installed(ctx: CreateContext, now: WorkerNow): Promise<Installed> {
  if (now.kind === 'none') {
    const release = ctx.given ?? (await loadRelease(ctx.world, ctx.options));
    const domain = ctx.options.domain ?? null;
    const bucket = bucketOf(ctx, now);
    return await deployKnowingAddress(ctx, release, {
      address: domain ?? '',
      domain,
      bucket,
      previous: null,
    });
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ctx.ref.name);
  }
  const hosted = withDomain(ctx.world, now.hosted, ctx.options.domain);
  if (hosted.address === '' || hosted.domain !== now.hosted.domain) {
    return await deployKnowingAddress(ctx, await sameRelease(ctx, now.release), hosted);
  }
  return { hosted, release: now.release ?? 'an unknown release', was_deployed: false };
}

function bucketOf(ctx: CreateContext, now: WorkerNow): string {
  return now.kind === 'openmind' ? now.hosted.bucket : `${ctx.options.name}-files`;
}

function checkState(state: InstanceState): void {
  if (state.database !== 'ready') {
    throw new Stopped(
      `The database did not open: ${state.fault ?? 'it gave no reason.'} Nothing was changed. Run npx openmind-host go-back to return to the release before, or upgrade to install a newer one.`,
    );
  }
  if (state.is_set_up !== false && !state.has_root_key) {
    throw new Stopped(
      'This instance already has data, and only its old root secret opens that data. Put ROOT_SECRET back from your recovery sheet in the Cloudflare dashboard under the Worker settings, then run the command again. Never make a new root secret for an instance with data.',
    );
  }
}

/** Gives a new instance its root secret. Answers whether it is one from an earlier instance. */
async function rootFor(
  ctx: CreateContext,
  door: Door,
  state: InstanceState,
  done: Installed,
): Promise<boolean> {
  const { world, ref, root: old } = ctx;
  if (old !== null) {
    await putSecrets(world, ref, { ROOT_SECRET: old });
    return true;
  }
  if (state.has_root_key) {
    return false;
  }
  if (((await door.backups()) ?? []).length > 0) {
    throw new Stopped(
      `The bucket ${done.hosted.bucket} holds backups of an earlier Openmind, and this new one has no root secret yet. To bring its data back, write the root secret from the recovery sheet to a file, and run npx openmind-host create --root-secret <file>. To begin anew instead, choose another name with --name <worker>.`,
    );
  }
  const root = makeRootSecret(world);
  printRecoverySheet(world, done.hosted.address, root);
  await putSecrets(world, ref, { ROOT_SECRET: root });
  return false;
}

/** A root secret in a file, so that it is never in the history of the terminal. */
function rootIn(world: World, path: string): string {
  const bytes = world.read(path);
  const root = bytes === null ? '' : new TextDecoder().decode(bytes).trim();
  if (!isRootSecret(root)) {
    throw new Stopped(
      `The file ${path} holds no root secret. It is one line of 43 letters, digits, dashes and underscores, as the recovery sheet shows it.`,
    );
  }
  return root;
}

async function finishCreate(ctx: CreateContext, door: Door, done: Installed): Promise<void> {
  const { world, ref } = ctx;
  const { state } = await door.wait(FIRST_ANSWER_MS, () => true);
  if (state === null) {
    throw new Stopped(
      `The instance does not answer at ${httpBase(done.hosted.address)} yet. A new address can take a while. Run npx openmind-host create again in a few minutes.`,
    );
  }
  checkState(state);
  if (state.is_set_up === true) {
    if (ctx.root !== null) {
      throw new Stopped(
        'This instance already has data. Another root secret would close all that is sealed in it, so the one it has was kept.',
      );
    }
    world.say(
      `This instance is already set up and runs release ${done.release}. Run npx openmind-host upgrade to install a newer release.`,
    );
    return;
  }
  const hasOld = await rootFor(ctx, door, state, done);
  const code = makeSetupCode(world);
  await putSecrets(world, ref, { SETUP_CODE: code });
  const has = await door.wait(SECRETS_MS, (now) => now.has_root_key && now.has_set_up_code);
  if (!has.is_wanted) {
    world.say('The secrets are not there yet. Wait a few minutes before you open the address.');
  }
  if (hasOld) {
    world.say(
      'The root secret of the earlier instance is in place. Run npx openmind-host restore to see its backups, and restore one in place of the set-up.',
    );
    return;
  }
  world.say(`Finish the set-up at ${setUpAddress(done.hosted.address)}`);
  world.say(`Your set-up code is: ${code}`);
}

/** Installs what runs once more, if it does not answer. That repairs a lost address or bucket. */
async function repaired(
  ctx: CreateContext,
  door: Door,
  now: WorkerNow,
  done: Installed,
): Promise<Installed> {
  if (done.was_deployed || (await stateNow(door)) !== null) {
    return done;
  }
  const running: OpenmindNow | null = now.kind === 'openmind' ? now : null;
  const release = await sameRelease(ctx, running?.release ?? null);
  ctx.world.say(`The instance does not answer, so release ${done.release} is installed again.`);
  return await deployKnowingAddress(ctx, release, done.hosted);
}

/** Installs an Openmind, or finishes and repairs what is there. */
export async function create(world: World, options: CreateOptions): Promise<number> {
  const given =
    options.release === undefined ? null : releaseFile(world, options.release, options.trust);
  const root = options.root_secret === undefined ? null : rootIn(world, options.root_secret);
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const ctx: CreateContext = { world, ref, options, given, root };
  const now = await currentWorker(world, ref);
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  const bucket = bucketOf(ctx, now);
  await ensureBucket(world, ref, bucket);
  const first = await installed(ctx, now);
  const place = { ...ref, address: first.hosted.address, bucket };
  await withDoor(world, place, async (door) => {
    const done = await repaired(ctx, door, now, first);
    await finishCreate(ctx, door, done);
  });
  return 0;
}
