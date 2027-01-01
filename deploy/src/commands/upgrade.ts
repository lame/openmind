import { currentWorker, resolveAccount, type WorkerRef } from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import { isFields, isList, type Json } from '../json.ts';
import { compareVersions, type Manifest } from '../manifest.ts';
import { loadRelease } from '../release-source.ts';
import type { Release } from '../release.ts';
import { Stopped } from '../stopped.ts';
import { wayBackWords } from '../way-back.ts';
import type { World } from '../world.ts';
import {
  addressFor,
  backupFirst,
  openmindAt,
  stateNow,
  workerRef,
  type OpenmindNow,
} from './common.ts';
import { deployRelease } from './deploy-release.ts';
import { putBack, reasonOf, rollbackCommand, waitHealthy } from './health.ts';

/** Options of upgrade. */
export interface UpgradeOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
  readonly without_backup: boolean;
}

interface UpgradeContext {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
  readonly release: Release;
  readonly old: OpenmindNow & { readonly release: string };
  /** How it was before, or null when it did not answer. */
  readonly before: InstanceState | null;
  readonly can_go_back: boolean;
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

function lastTag(migrations: Json | undefined): string | null {
  const last = isList(migrations) ? migrations.at(-1) : undefined;
  const tag = isFields(last) ? last['tag'] : undefined;
  return typeof tag === 'string' ? tag : null;
}

/** Cloudflare puts no version back from before a change to the classes that hold the data. */
function canGoBack(manifest: Manifest, old: OpenmindNow): boolean {
  const next = lastTag(manifest.worker['migrations']);
  return old.migration_tag === null || next === null || next === old.migration_tag;
}

function worked(before: InstanceState | null): boolean {
  return before?.database === 'ready';
}

async function recover(ctx: UpgradeContext, reason: string): Promise<void> {
  const { world, ref, old } = ctx;
  if (!ctx.can_go_back) {
    world.say(
      `${reason} Cloudflare cannot put release ${old.release} back after this change. Your data is kept. Install a newer release with npx openmind-host upgrade as soon as there is one.`,
    );
    return;
  }
  const health = await putBack(world, ctx, {
    version_id: old.version_id,
    wanted: {
      release: old.release,
      steps_known: null,
      needs_root_key: ctx.before?.has_root_key === true,
    },
  });
  if (health === null) {
    world.say(
      `${reason} Cloudflare did not put release ${old.release} back. Run this command yourself: ${rollbackCommand(ref, old.version_id)}`,
    );
  } else if (health.kind === 'healthy') {
    world.say(`${reason} Release ${old.release} is running again.`);
  } else {
    const same = worked(ctx.before) ? '' : ' It did not work before the upgrade either.';
    world.say(
      `${reason} Release ${old.release} is back, but it does not work: ${reasonOf(health, old.release)}${same}`,
    );
  }
}

/** Deploys. If that fails, says whether the new version runs all the same. */
async function deployed(ctx: UpgradeContext): Promise<string | null> {
  const { world, ref, old } = ctx;
  const previous = ctx.can_go_back ? { version_id: old.version_id, release: old.release } : null;
  try {
    await deployRelease(world, ref, ctx.release, {
      hosted: { ...old.hosted, previous },
    });
    return null;
  } catch (error) {
    if (!(error instanceof Stopped)) {
      throw error;
    }
    const live = await currentWorker(world, ref);
    if (live.kind === 'openmind' && live.version_id === old.version_id) {
      throw new Stopped(`${error.message} Release ${old.release} still runs, as before.`);
    }
    return error.message;
  }
}

/** Only said when this release has changed the database, also if it does not work after that. */
async function sayWayBack({ world, door, before }: UpgradeContext): Promise<void> {
  const wayBack = (await stateNow(door))?.way_back ?? null;
  const words = wayBackWords(wayBack, world.now());
  if (words !== null && wayBack?.at_ms !== before?.way_back?.at_ms) {
    world.say(words);
  }
}

async function deployAndCheck(ctx: UpgradeContext): Promise<number> {
  const { manifest } = ctx.release;
  const fault = await deployed(ctx);
  if (fault !== null) {
    await recover(ctx, fault);
    return 1;
  }
  const health = await waitHealthy(ctx.door, {
    release: manifest.version,
    steps_known: manifest.schema_version,
    needs_root_key: ctx.before?.has_root_key === true,
  });
  if (health.kind === 'healthy') {
    ctx.world.say(`The instance is now running release ${manifest.version}.`);
    await sayWayBack(ctx);
    return 0;
  }
  await sayWayBack(ctx);
  await recover(ctx, reasonOf(health, manifest.version));
  return 1;
}

/** Installs a newer release, taking a backup first and going back when it does not work. */
export async function upgrade(world: World, options: UpgradeOptions): Promise<number> {
  const release = await loadRelease(world, { release: options.release, trust: options.trust });
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const now = await openmindAt(world, ref);
  if (now.release === null) {
    throw new Stopped(
      'The running release did not say its version. Run npx openmind-host doctor, then try again.',
    );
  }
  checkVersion(release.manifest, now.release);
  const old = { ...now, release: now.release };
  const place = { ...ref, address: addressFor(now.hosted), bucket: now.hosted.bucket };
  return await withDoor(world, place, async (door) => {
    const before = await stateNow(door);
    const can_go_back = canGoBack(release.manifest, old);
    if (!can_go_back) {
      world.say(
        `Release ${release.manifest.version} changes how Cloudflare keeps the data, so you cannot go back to release ${old.release} after it.`,
      );
    }
    await backupFirst(world, door, before, options.without_backup);
    return await deployAndCheck({ world, ref, door, release, old, before, can_go_back });
  });
}
