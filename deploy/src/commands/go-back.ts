import { resolveAccount, type WorkerRef } from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import type { World } from '../world.ts';
import { addressFor, backupFirst, openmindAt, stateNow, workerRef } from './common.ts';
import { putBack, reasonOf, rollbackCommand, type Place } from './health.ts';

/** Options of go-back. */
export interface GoBackOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly without_backup: boolean;
}

interface GoBackContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
  readonly previous: { readonly version_id: string; readonly release: string };
  readonly running: { readonly version_id: string; readonly release: string | null };
}

async function goForward(ctx: GoBackContext, place: Place, reason: string): Promise<void> {
  const { world, ref } = ctx;
  const { release } = place.wanted;
  const health = await putBack(world, ctx, place);
  if (health === null) {
    world.say(
      `${reason} Cloudflare did not put release ${release} back. Run this command yourself: ${rollbackCommand(ref, place.version_id)}`,
    );
  } else if (health.kind === 'healthy') {
    world.say(
      `${reason} The instance cannot go back past this point. Release ${release} is running again.`,
    );
  } else {
    world.say(
      `${reason} Release ${release} is back, but it does not work: ${reasonOf(health, release)}`,
    );
  }
}

/** A database that did not open has taken nothing new, so there is nothing to save. */
async function saveFirst(
  ctx: GoBackContext,
  before: InstanceState | null,
  withoutBackup: boolean,
): Promise<void> {
  if (before?.database === 'refused') {
    ctx.world.say(
      `The database did not open with this release: ${before.fault ?? 'it gave no reason.'} So nothing new is in it, and no backup is needed.`,
    );
    return;
  }
  await backupFirst(ctx.world, ctx.door, before, withoutBackup);
}

async function goBackInside(ctx: GoBackContext, withoutBackup: boolean): Promise<number> {
  const { world, previous, running } = ctx;
  const before = await stateNow(ctx.door);
  await saveFirst(ctx, before, withoutBackup);
  const needs_root_key = before?.has_root_key === true;
  const health = await putBack(world, ctx, {
    version_id: previous.version_id,
    wanted: { release: previous.release, steps_known: null, needs_root_key },
  });
  if (health === null) {
    world.say(
      `Release ${running.release ?? 'that ran before'} still runs. Nothing was changed. If it does not work, install a newer release with npx openmind-host upgrade.`,
    );
    return 1;
  }
  if (health.kind === 'healthy') {
    world.say(`The instance is now running release ${previous.release}.`);
    return 0;
  }
  const release = before?.release ?? running.release ?? '';
  await goForward(
    ctx,
    {
      version_id: running.version_id,
      wanted: { release, steps_known: before?.steps_known ?? null, needs_root_key },
    },
    reasonOf(health, previous.release),
  );
  return 1;
}

/** Puts the release before the running one back, and returns if the database refuses it. */
export async function goBack(world: World, options: GoBackOptions): Promise<number> {
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const now = await openmindAt(world, ref);
  const { previous, bucket } = now.hosted;
  if (previous === null) {
    world.say('This instance has no earlier release to go back to. There is nothing to do.');
    return 1;
  }
  const place = { ...ref, address: addressFor(now.hosted), bucket };
  return await withDoor(
    world,
    place,
    async (door) =>
      await goBackInside({ world, ref, door, previous, running: now }, options.without_backup),
  );
}
