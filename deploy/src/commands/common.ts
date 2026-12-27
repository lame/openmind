import type { WorkerRef } from '../cloudflare.ts';
import type { Door, InstanceState } from '../door.ts';
import type { Hosted } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';

/** The name and account options that every command shares. */
export interface CommonOptions {
  readonly name: string;
  readonly account: string | undefined;
}

export interface OpenmindNow {
  readonly version_id: string;
  readonly release: string | null;
  readonly hosted: Hosted;
}

/** The Worker name and account a command works in. */
export function refFor(name: string, account: string | undefined): WorkerRef | null {
  if (account === undefined) {
    return null;
  }
  return { name, account };
}

export function workerRef(name: string, account: string): WorkerRef {
  return { name, account };
}

function releaseWord(release: string | null): string {
  return release === null ? 'an unknown release' : `release ${release}`;
}

/** The address to reach the instance at, from HOSTED or the given domain. */
export function addressFor(hosted: Hosted, fallback: string | undefined): string {
  if (hosted.address !== '') {
    return hosted.address;
  }
  if (hosted.domain !== null) {
    return hosted.domain;
  }
  if (fallback !== undefined && fallback !== '') {
    return fallback;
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

/** The database must be ready before an upgrade or a go-back. */
export function requireReady(state: InstanceState): void {
  if (state.database !== 'ready') {
    const fault = state.fault ?? 'It gave no reason.';
    throw new Stopped(
      `The database is not ready: ${fault} Fix the database first, then run the command again.`,
    );
  }
}

/** Takes a backup before a change unless the person said not to. */
export async function backupFirst(
  world: World,
  door: Door,
  state: InstanceState,
  withoutBackup: boolean,
): Promise<void> {
  if (!state.is_set_up) {
    return;
  }
  if (withoutBackup) {
    world.say(
      'No backup will be made before this change. If something goes wrong, changes since the last backup may be lost.',
    );
    return;
  }
  const done = await door.backup();
  world.say(`A backup was made at ${done.made_at}.`);
}

export { releaseWord };
