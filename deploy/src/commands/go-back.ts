import { currentWorker, resolveAccount, rollback, type WorkerRef } from '../cloudflare.ts';
import { withDoor, type Door } from '../door.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import {
  addressFor,
  backupFirst,
  missingOpenmind,
  notOpenmind,
  requireReady,
  rollbackCommand,
  workerRef,
} from './common.ts';
import { waitHealthy } from './health.ts';

const HEALTH_WAIT_MS = 300_000;

/** Options of go-back. */
export interface GoBackOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly without_backup: boolean;
}

interface Running {
  readonly version_id: string;
  readonly release: string;
}

interface RunningKnown extends Running {
  readonly steps_known: number;
}

interface GoBackContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
  readonly previous: Running;
  readonly running: Running;
  readonly withoutBackup: boolean;
}

interface DoorContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
}

async function rollForward(
  ctx: DoorContext,
  running: RunningKnown,
  failed: string,
): Promise<number> {
  try {
    await rollback(
      ctx.world,
      ctx.ref,
      running.version_id,
      `Go forward to release ${running.release}`,
    );
  } catch (error) {
    if (!(error instanceof Stopped)) {
      throw error;
    }
    ctx.world.say(error.message);
    ctx.world.say(
      `Run this command yourself to put release ${running.release} back: ${rollbackCommand(ctx.ref, running.version_id)}`,
    );
    return 1;
  }
  const health = await waitHealthy(
    ctx.world,
    ctx.door,
    { release: running.release, steps_known: running.steps_known, fail_on_refused: true },
    HEALTH_WAIT_MS,
  );
  if (health.kind === 'healthy') {
    ctx.world.say(
      `${failed} The instance cannot go back past this point. Release ${running.release} is running again.`,
    );
    return 1;
  }
  ctx.world.say(
    `${failed} Cloudflare could not put release ${running.release} back either. Run this command yourself: ${rollbackCommand(ctx.ref, running.version_id)}`,
  );
  return 1;
}

async function goBackInside(ctx: GoBackContext): Promise<number> {
  const state = await ctx.door.state();
  requireReady(state);
  await backupFirst(ctx.world, ctx.door, state, ctx.withoutBackup);
  const current: RunningKnown = {
    version_id: ctx.running.version_id,
    release: ctx.running.release,
    steps_known: state.steps_known,
  };
  await rollback(
    ctx.world,
    ctx.ref,
    ctx.previous.version_id,
    `Go back to release ${ctx.previous.release}`,
  );
  const health = await waitHealthy(
    ctx.world,
    ctx.door,
    { release: ctx.previous.release, steps_known: null, fail_on_refused: true },
    HEALTH_WAIT_MS,
  );
  if (health.kind === 'healthy') {
    ctx.world.say(`The instance is now running release ${ctx.previous.release}.`);
    return 0;
  }
  if (health.kind === 'refused') {
    const fault = health.state.fault ?? 'the database refused it.';
    return await rollForward(
      ctx,
      current,
      `Release ${ctx.previous.release} cannot read this database: ${fault}`,
    );
  }
  return await rollForward(
    ctx,
    current,
    `Release ${ctx.previous.release} did not start within 5 minutes.`,
  );
}

/** Puts the release before the running one back, and returns if the database refuses it. */
export async function goBack(world: World, options: GoBackOptions): Promise<number> {
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const now = await currentWorker(world, ref);
  if (now.kind === 'none') {
    throw missingOpenmind(ref.name);
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  const previous = now.hosted.previous;
  if (previous === null) {
    world.say('This instance has no earlier release to go back to. There is nothing to do.');
    return 1;
  }
  if (now.release === null) {
    throw new Stopped(
      'The running release did not say its version. Run npx openmind-host doctor, then try again.',
    );
  }
  const address = addressFor(now.hosted, undefined);
  const running: Running = { version_id: now.version_id, release: now.release };
  return await withDoor(
    world,
    { name: ref.name, account: ref.account, address },
    async (door) =>
      await goBackInside({
        world,
        ref,
        door,
        previous,
        running,
        withoutBackup: options.without_backup,
      }),
  );
}
