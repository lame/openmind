import { inUtc, later } from './days.ts';
import { minutesOf } from './day-grid.ts';
import type { Spot } from './moving.ts';

export interface Taken extends Spot {
  readonly id: string;
}

export type Clash =
  | { readonly kind: 'past' }
  | { readonly kind: 'teacher'; readonly with: string }
  | { readonly kind: 'room'; readonly with: string };

interface ClockNow {
  readonly day: string;
  readonly time: string;
}

interface About {
  readonly id?: string;
  readonly now: ClockNow;
  readonly was?: Spot;
}

type Side = 'who' | 'room';

const QUARTER = 15;
const LAST_MINUTE = 1440;

const lineStart = (spot: { readonly day: string; readonly start: number }): number =>
  inUtc(spot.day).getTime() / 60000 + spot.start;

function overlapOf(
  spot: Spot,
  others: readonly Taken[],
  id: string | undefined,
  side: Side,
): Taken | undefined {
  const from = lineStart(spot);
  const to = from + spot.minutes;
  const wanted = spot[side];
  if (wanted === null) {
    return undefined;
  }
  let found: Taken | undefined;
  let earliest = Infinity;
  for (const other of others) {
    const start = lineStart(other);
    const matches =
      other.id !== id &&
      other[side] === wanted &&
      start < to &&
      from < start + other.minutes &&
      start < earliest;
    if (matches) {
      found = other;
      earliest = start;
    }
  }
  return found;
}

const sameStart = (was: Spot | undefined, spot: Spot): boolean =>
  was?.day === spot.day && was.start === spot.start;

export function clashOf(spot: Spot, others: readonly Taken[], about: About): Clash | undefined {
  const now = lineStart({ day: about.now.day, start: minutesOf(about.now.time) });
  const from = lineStart(spot);
  if ((from < now && !sameStart(about.was, spot)) || from + spot.minutes <= now) {
    return { kind: 'past' };
  }
  const teacher = overlapOf(spot, others, about.id, 'who');
  if (teacher !== undefined) {
    return { kind: 'teacher', with: teacher.id };
  }
  const room = overlapOf(spot, others, about.id, 'room');
  if (room !== undefined) {
    return { kind: 'room', with: room.id };
  }
  return undefined;
}

export function firstFree(spot: Spot, others: readonly Taken[], now: ClockNow): Spot {
  const first = Math.max(0, Math.ceil(spot.start / QUARTER) * QUARTER);
  for (
    let start = first;
    start < LAST_MINUTE && start + spot.minutes <= LAST_MINUTE;
    start += QUARTER
  ) {
    const candidate = { ...spot, start };
    if (clashOf(candidate, others, { now }) === undefined) {
      return candidate;
    }
  }
  return { ...spot, day: later(spot.day, 1) };
}

function mostOf(
  plans: readonly { readonly who: string | null; readonly room: string | null }[],
  side: Side,
): string | null {
  const counts = new Map<string, number>();
  for (const plan of plans) {
    const name = plan[side];
    if (name !== null) {
      counts.set(name, (counts.get(name) ?? 0) + 1);
    }
  }
  let best: string | null = null;
  let bestCount = 0;
  for (const [name, count] of counts) {
    if (count > bestCount) {
      best = name;
      bestCount = count;
    }
  }
  return best;
}

export function usualOf(
  plans: readonly { readonly who: string | null; readonly room: string | null }[],
): { readonly who: string | null; readonly room: string | null } {
  return { who: mostOf(plans, 'who'), room: mostOf(plans, 'room') };
}

/** The usual teacher and room, each only where nobody is named yet and if it is free then. */
export function usualIfFree(
  spot: Spot,
  usual: { readonly who: string | null; readonly room: string | null },
  others: readonly Taken[],
): Spot {
  const filled = { ...spot, who: spot.who ?? usual.who, room: spot.room ?? usual.room };
  const isTaken = (side: Side): boolean =>
    spot[side] === null && overlapOf(filled, others, undefined, side) !== undefined;
  return {
    ...filled,
    who: isTaken('who') ? null : filled.who,
    room: isTaken('room') ? null : filled.room,
  };
}
