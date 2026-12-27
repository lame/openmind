import type { Door, InstanceState } from '../door.ts';
import type { World } from '../world.ts';

const POLL_MS = 2_000;

/** What a healthy instance should say through the door. */
export interface Wanted {
  readonly release: string;
  readonly steps_known: number | null;
  readonly fail_on_refused: boolean;
}

export type HealthResult =
  | { readonly kind: 'healthy'; readonly state: InstanceState }
  | { readonly kind: 'refused'; readonly state: InstanceState }
  | { readonly kind: 'timeout'; readonly state: InstanceState | null };

function classify(state: InstanceState | null, wanted: Wanted): HealthResult | null {
  if (state === null) {
    return null;
  }
  if (state.release !== wanted.release) {
    return null;
  }
  if (state.database === 'refused' && wanted.fail_on_refused) {
    return { kind: 'refused', state };
  }
  const stepsMatch = wanted.steps_known === null || state.steps_known === wanted.steps_known;
  if (state.database === 'ready' && stepsMatch) {
    return { kind: 'healthy', state };
  }
  return null;
}

/** Polls the door until the wanted release is healthy, refused, or the wait runs out. */
export async function waitHealthy(
  world: World,
  door: Door,
  wanted: Wanted,
  waitMs: number,
): Promise<HealthResult> {
  const deadline = world.now() + waitMs;
  const most = Math.floor(waitMs / POLL_MS) + 1;
  let last: InstanceState | null = null;
  for (let attempt = 0; attempt < most; attempt += 1) {
    if (attempt > 0 && world.now() >= deadline) {
      break;
    }
    const state = await door.tryState();
    if (state !== null) {
      last = state;
    }
    const result = classify(state, wanted);
    if (result !== null) {
      return result;
    }
    if (attempt + 1 < most) {
      await world.wait(POLL_MS);
    }
  }
  return { kind: 'timeout', state: last };
}
