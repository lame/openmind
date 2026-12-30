import { rollback, type WorkerRef } from '../cloudflare.ts';
import type { Door, InstanceState, Waited } from '../door.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';

const HEALTH_WAIT_MS = 300_000;

/** What a healthy instance should say through the door. */
export interface Wanted {
  readonly release: string;
  readonly steps_known: number | null;
  /** Each version has its own secrets, so an old one may lack the root secret. */
  readonly needs_root_key: boolean;
}

export type HealthResult =
  | { readonly kind: 'healthy' }
  | { readonly kind: 'refused'; readonly fault: string }
  | { readonly kind: 'no_root_key' }
  | { readonly kind: 'timeout'; readonly heard: string | null };

function isHealthy(state: InstanceState, wanted: Wanted): boolean {
  return (
    state.database === 'ready' &&
    (wanted.steps_known === null || state.steps_known === wanted.steps_known) &&
    (!wanted.needs_root_key || state.has_root_key)
  );
}

function resultOf({ state, is_wanted }: Waited, wanted: Wanted): HealthResult {
  if (state === null || !is_wanted) {
    return { kind: 'timeout', heard: state === null ? null : (state.release ?? 'no release') };
  }
  if (state.database === 'refused') {
    return { kind: 'refused', fault: state.fault ?? 'it gave no reason.' };
  }
  if (!isHealthy(state, wanted)) {
    return state.has_root_key ? { kind: 'timeout', heard: state.release } : { kind: 'no_root_key' };
  }
  return { kind: 'healthy' };
}

/** Waits until the wanted release answers, and says how it is. */
export async function waitHealthy(door: Door, wanted: Wanted): Promise<HealthResult> {
  const heard = await door.wait(HEALTH_WAIT_MS, (state) => state.release === wanted.release);
  return resultOf(heard, wanted);
}

/** Why a release does not work, in words. */
export function reasonOf(health: HealthResult, release: string): string {
  if (health.kind === 'refused') {
    return `Release ${release} could not open the database: ${health.fault}`;
  }
  if (health.kind === 'no_root_key') {
    return `Release ${release} was installed before the root secret was set, so it cannot open what is sealed.`;
  }
  if (health.kind === 'timeout' && health.heard !== null) {
    return `Release ${release} did not become ready within 5 minutes.`;
  }
  return `Release ${release} did not answer within 5 minutes.`;
}

/** A version to put back, and what it is called. */
export interface Place {
  readonly version_id: string;
  readonly wanted: Wanted;
}

/** The Wrangler command a person can run themselves to put a version back. */
export function rollbackCommand(ref: WorkerRef, versionId: string): string {
  return `CLOUDFLARE_ACCOUNT_ID=${ref.account} npx wrangler rollback ${versionId} --name ${ref.name} --yes`;
}

/** Puts a version back and says how it is then, or null when Cloudflare did not do it. */
export async function putBack(
  world: World,
  at: { readonly ref: WorkerRef; readonly door: Door },
  place: Place,
): Promise<HealthResult | null> {
  try {
    await rollback(world, at.ref, place.version_id, `Back to release ${place.wanted.release}`);
  } catch (error) {
    if (!(error instanceof Stopped)) {
      throw error;
    }
    world.say(error.message);
    return null;
  }
  return await waitHealthy(at.door, place.wanted);
}
