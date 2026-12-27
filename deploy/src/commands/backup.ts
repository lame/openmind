import { currentWorker, resolveAccount } from '../cloudflare.ts';
import { withDoor, type BackupDone } from '../door.ts';
import type { World } from '../world.ts';
import { addressFor, missingOpenmind, notOpenmind, requireReady, workerRef } from './common.ts';

/** Options of backup. */
export interface BackupOptions {
  readonly name: string;
  readonly account: string | undefined;
}

/** Makes a backup through the door and says when it was made. */
export async function backup(world: World, options: BackupOptions): Promise<number> {
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const now = await currentWorker(world, ref);
  if (now.kind === 'none') {
    throw missingOpenmind(ref.name);
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  const address = addressFor(now.hosted, undefined);
  const done: BackupDone = await withDoor(
    world,
    { name: ref.name, account: ref.account, address },
    async (door) => {
      const state = await door.state();
      requireReady(state);
      return await door.backup();
    },
  );
  world.say(`A backup was made at ${done.made_at}. It lies in the ${now.hosted.bucket} bucket.`);
  return 0;
}
