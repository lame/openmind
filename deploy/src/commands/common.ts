import { currentWorker, type WorkerNow, type WorkerRef } from '../cloudflare.ts';
import type { Door, InstanceState } from '../door.ts';
import type { Hosted } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';

/** The name and account options that every command shares. */
export interface CommonOptions {
  readonly name: string;
  readonly account: string | undefined;
}

/** An Openmind that runs, as Cloudflare describes it. */
export type OpenmindNow = Extract<WorkerNow, { kind: 'openmind' }>;

export function workerRef(name: string, account: string): WorkerRef {
  return { name, account };
}

/** The address to reach the instance at, from HOSTED. */
export function addressFor(hosted: Hosted): string {
  if (hosted.address !== '') {
    return hosted.address;
  }
  if (hosted.domain !== null) {
    return hosted.domain;
  }
  throw new Stopped(
    'The instance does not have its address written down yet. Run npx openmind-host create again to finish it.',
  );
}

/** Describes an instance that is not an Openmind, so a caller can stop with what to do. */
export function notOpenmind(name: string): Stopped {
  return new Stopped(
    `A Worker named ${name} already exists, and it is not an Openmind. Choose another name with --name <worker>.`,
  );
}

/** The Wrangler command a person can run themselves to put a version back. */
export function rollbackCommand(ref: WorkerRef, versionId: string): string {
  return `CLOUDFLARE_ACCOUNT_ID=${ref.account} npx wrangler rollback ${versionId} --name ${ref.name} --yes`;
}

export function missingOpenmind(name: string): Stopped {
  return new Stopped(
    `There is no Worker named ${name} in this Cloudflare account. Run npx openmind-host create first.`,
  );
}

/** The Openmind of that name, or a stop that says what is there instead. */
export async function openmindAt(world: World, ref: WorkerRef): Promise<OpenmindNow> {
  const now = await currentWorker(world, ref);
  if (now.kind === 'none') {
    throw missingOpenmind(ref.name);
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  return now;
}

/** How long an instance that runs may take to answer. */
export const ANSWER_MS = 30_000;

/** What the instance says about itself now, or null when it does not answer. */
export async function stateNow(door: Door): Promise<InstanceState | null> {
  return (await door.wait(ANSWER_MS, () => true)).state;
}

/** Why no backup can be made, or null when one can. */
export function noBackupBecause(state: InstanceState | null): string | null {
  if (state === null) {
    return 'The instance does not answer, so no backup can be made.';
  }
  if (state.database !== 'ready') {
    return `The database did not open, so no backup can be made: ${state.fault ?? 'it gave no reason.'}`;
  }
  return null;
}

/**
 * Takes a backup before a change, unless the person said not to. An instance that is broken can't
 * make one, and then only the person can say that the change goes on.
 */
export async function backupFirst(
  world: World,
  door: Door,
  state: InstanceState | null,
  withoutBackup: boolean,
): Promise<void> {
  if (state?.is_set_up === false) {
    return;
  }
  const obstacle = noBackupBecause(state);
  if (withoutBackup) {
    world.say(
      `${obstacle ?? 'No backup will be made before this change.'} If something goes wrong, changes since the last backup may be lost.`,
    );
    return;
  }
  if (obstacle !== null) {
    throw new Stopped(
      `${obstacle} Nothing was changed. To go on without a backup, run the same command with --without-backup.`,
    );
  }
  const done = await door.backup(state?.backup ?? null);
  world.say(`A backup was made at ${done.made_at}.`);
}
