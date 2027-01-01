import { currentWorker, ensureBucket, putSecrets, resolveAccount } from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import { releaseFile } from '../release-source.ts';
import { isRootSecret, makeRootSecret, makeSetupCode } from '../secrets.ts';
import { httpBase, setUpAddress } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { notOpenmind, workerRef } from './common.ts';
import {
  bucketOf,
  checkDomain,
  checkState,
  FIRST_ANSWER_MS,
  installed,
  type InstallContext,
  type InstallOptions,
  type Installed,
  printRecoverySheet,
  repaired,
} from './install.ts';

const SECRETS_MS = 60_000;

/** Options of create. */
export interface CreateOptions extends InstallOptions {
  /** A file with the root secret of an earlier instance, to open its backups. */
  readonly root_secret: string | undefined;
}

/** Gives a new instance its root secret. Answers whether it is one from an earlier instance. */
async function rootFor(
  ctx: InstallContext,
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

async function finishCreate(ctx: InstallContext, door: Door, done: Installed): Promise<void> {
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

/** Installs an Openmind, or finishes and repairs what is there. */
export async function create(world: World, options: CreateOptions): Promise<number> {
  const given =
    options.release === undefined ? null : releaseFile(world, options.release, options.trust);
  const root = options.root_secret === undefined ? null : rootIn(world, options.root_secret);
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const ctx: InstallContext = { world, ref, options, given, root };
  const now = await currentWorker(world, ref);
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  await checkDomain(ctx, now);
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
