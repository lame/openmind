import { currentWorker, resolveAccount, rollback, type WorkerRef } from '../cloudflare.ts';
import { withDoor, type Door } from '../door.ts';
import { compareVersions, type Manifest } from '../manifest.ts';
import { loadRelease } from '../release-source.ts';
import type { Release } from '../release.ts';
import type { Hosted } from '../settings.ts';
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
import { deployRelease } from './deploy-release.ts';
import { waitHealthy, type HealthResult } from './health.ts';

const HEALTH_WAIT_MS = 300_000;

/** Options of upgrade. */
export interface UpgradeOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
  readonly without_backup: boolean;
}

interface UpgradePlace {
  readonly version_id: string;
  readonly release: string;
}

interface Existing {
  readonly version_id: string;
  readonly release: string;
  readonly hosted: Hosted;
}

interface UpgradeContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
  readonly release: Release;
  readonly old: Existing;
}

interface DoorContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
}

function checkVersion(manifest: Manifest, current: string): void {
  if (compareVersions(manifest.version, current) === 0) {
    throw new Stopped(
      `Release ${manifest.version} is already running. Run npx openmind-host go-back to return to the release before it.`,
    );
  }
  if (compareVersions(manifest.version, current) < 0) {
    throw new Stopped(
      `Release ${manifest.version} is older than release ${current}, which is running. Run npx openmind-host go-back to return to the release before it.`,
    );
  }
  if (compareVersions(manifest.upgrades_from, current) > 0) {
    throw new Stopped(
      `Release ${manifest.version} can only be installed from release ${manifest.upgrades_from} or newer. Install release ${manifest.upgrades_from} first, then run upgrade again.`,
    );
  }
}

function wrongReason(health: HealthResult, version: string): string {
  if (health.kind === 'refused') {
    const fault = health.state.fault ?? 'the database refused it.';
    return `Release ${version} could not start: ${fault}`;
  }
  const state = health.kind === 'timeout' ? health.state : null;
  if (state === null) {
    return `Release ${version} did not answer within 5 minutes.`;
  }
  if (state.fault !== null && state.fault !== '') {
    return `Release ${version} did not become ready within 5 minutes: ${state.fault}`;
  }
  return `Release ${version} did not become ready within 5 minutes.`;
}

async function putBack(ctx: DoorContext, place: UpgradePlace): Promise<boolean> {
  try {
    await rollback(ctx.world, ctx.ref, place.version_id, `Go back to release ${place.release}`);
  } catch (error) {
    if (error instanceof Stopped) {
      ctx.world.say(error.message);
      return false;
    }
    throw error;
  }
  const health = await waitHealthy(
    ctx.world,
    ctx.door,
    { release: place.release, steps_known: null, fail_on_refused: true },
    HEALTH_WAIT_MS,
  );
  return health.kind === 'healthy';
}

async function recover(ctx: UpgradeContext, health: HealthResult): Promise<void> {
  const reason = wrongReason(health, ctx.release.manifest.version);
  const back = await putBack(ctx, {
    version_id: ctx.old.version_id,
    release: ctx.old.release,
  });
  if (back) {
    ctx.world.say(`${reason} Release ${ctx.old.release} is running again.`);
    return;
  }
  ctx.world.say(
    `${reason} Cloudflare could not put release ${ctx.old.release} back. Run this command yourself: ${rollbackCommand(ctx.ref, ctx.old.version_id)}`,
  );
}

async function deployAndCheck(ctx: UpgradeContext): Promise<number> {
  const hosted = {
    ...ctx.old.hosted,
    previous: { version_id: ctx.old.version_id, release: ctx.old.release },
  };
  await deployRelease(ctx.world, ctx.ref, ctx.release, hosted);
  const health = await waitHealthy(
    ctx.world,
    ctx.door,
    {
      release: ctx.release.manifest.version,
      steps_known: ctx.release.manifest.schema_version,
      fail_on_refused: true,
    },
    HEALTH_WAIT_MS,
  );
  if (health.kind === 'healthy') {
    ctx.world.say(`The instance is now running release ${ctx.release.manifest.version}.`);
    return 0;
  }
  await recover(ctx, health);
  return 1;
}

async function noteLive(ctx: UpgradeContext): Promise<UpgradeContext> {
  const live = await currentWorker(ctx.world, ctx.ref);
  if (live.kind !== 'openmind') {
    throw missingOpenmind(ctx.ref.name);
  }
  return {
    ...ctx,
    old: {
      version_id: live.version_id,
      release: live.release ?? ctx.old.release,
      hosted: live.hosted,
    },
  };
}

async function performUpgrade(ctx: UpgradeContext, withoutBackup: boolean): Promise<number> {
  const state = await ctx.door.state();
  requireReady(state);
  await backupFirst(ctx.world, ctx.door, state, withoutBackup);
  return await deployAndCheck(await noteLive(ctx));
}

/** Installs a newer release, taking a backup first and going back when it does not work. */
export async function upgrade(world: World, options: UpgradeOptions): Promise<number> {
  const release = await loadRelease(world, { release: options.release, trust: options.trust });
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const now = await currentWorker(world, ref);
  if (now.kind === 'none') {
    throw missingOpenmind(ref.name);
  }
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  if (now.release === null) {
    throw new Stopped(
      'The running release did not say its version. Run npx openmind-host doctor, then try again.',
    );
  }
  checkVersion(release.manifest, now.release);
  const old: Existing = {
    version_id: now.version_id,
    release: now.release,
    hosted: now.hosted,
  };
  const address = addressFor(now.hosted, undefined);
  let code = 0;
  await withDoor(world, { name: ref.name, account: ref.account, address }, async (door) => {
    code = await performUpgrade({ world, ref, door, release, old }, options.without_backup);
  });
  return code;
}
