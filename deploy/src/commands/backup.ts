import { resolveAccount } from '../cloudflare.ts';
import { withDoor } from '../door.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { addressFor, noBackupBecause, openmindAt, stateNow, workerRef } from './common.ts';

/** Options of backup. */
export interface BackupOptions {
  readonly name: string;
  readonly account: string | undefined;
}

/** Makes a backup through the door and says when it was made. */
export async function backup(world: World, options: BackupOptions): Promise<number> {
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const { hosted } = await openmindAt(world, ref);
  const place = { ...ref, address: addressFor(hosted), bucket: hosted.bucket };
  const done = await withDoor(world, place, async (door) => {
    const state = await stateNow(door);
    const obstacle = noBackupBecause(state);
    if (obstacle !== null) {
      throw new Stopped(
        `${obstacle} Run npx openmind-host doctor to see what is wrong. Upgrade or go-back may repair it.`,
      );
    }
    return await door.backup(state?.backup ?? null);
  });
  world.say(`A backup was made at ${done.made_at}. It lies in the ${hosted.bucket} bucket.`);
  return 0;
}
