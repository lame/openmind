import type { Arrow } from './arrows.ts';
import { later } from './days.ts';
import type { Span } from './side-by-side.ts';

/** Where a session stands, or would stand. */
export interface Spot {
  readonly day: string;
  readonly start: number;
  readonly minutes: number;
  readonly who: string | null;
  readonly room: string | null;
}

/** What a column stands for. What it does not say stays as it was. */
export interface Target {
  readonly day: string;
  readonly who?: string | null;
  readonly room?: string | null;
}

export type Step =
  | { readonly kind: 'time'; readonly by: 1 | -1 }
  | { readonly kind: 'length'; readonly by: 1 | -1 }
  | { readonly kind: 'across'; readonly by: 1 | -1 }
  | { readonly kind: 'week'; readonly by: 1 | -1 };

const QUARTER = 15;
/** Emails about a change wait this long, unless the session starts sooner. */
const EMAIL_WAIT_MINUTES = 11;
const HALF_QUARTER = QUARTER / 2;
const LAST_MINUTE = 1440;
const LAST_HALF = 23 * 60 + 30;

interface Column {
  readonly left: number;
  readonly right: number;
}

interface Grid {
  readonly top: number;
  readonly hourPx: number;
  readonly from: number;
}

const floorQuarter = (minute: number): number => Math.floor(minute / QUARTER) * QUARTER;
const ceilQuarter = (minute: number): number => Math.ceil(minute / QUARTER) * QUARTER;
const snapped = (minute: number): number => Math.round(minute / QUARTER) * QUARTER;
const quarterBefore = (minute: number): number => ceilQuarter(minute) - QUARTER;

/** A minute of the day as the API writes a time, such as "09:05". */
export function clockAt(minutes: number): string {
  const whole = Math.max(0, Math.min(LAST_MINUTE, Math.floor(minutes)));
  const hours = Math.floor(whole / 60);
  const rest = whole % 60;
  return `${String(hours).padStart(2, '0')}:${String(rest).padStart(2, '0')}`;
}

/** Whether emails about a change wait, as the session starts later than the wait goes on. */
export const emailsWait = (now: Date, startsAt: Date): boolean =>
  now.getTime() + EMAIL_WAIT_MINUTES * 60 * 1000 < startsAt.getTime();

export const isSameSpot = (a: Spot, b: Spot): boolean =>
  a.day === b.day &&
  a.start === b.start &&
  a.minutes === b.minutes &&
  a.who === b.who &&
  a.room === b.room;

const isInside = (x: number, one: Column): boolean => x >= one.left && x <= one.right;

function nearerInGap(x: number, one: Column, next: Column | undefined, index: number): number {
  if (next === undefined || x <= one.right || x >= next.left) {
    return -1;
  }
  return x - one.right <= next.left - x ? index : index + 1;
}

export function columnAt(x: number, columns: readonly Column[]): number {
  const first = columns[0];
  const last = columns.at(-1);
  if (first === undefined || last === undefined) {
    return -1;
  }
  if (x <= first.left) {
    return 0;
  }
  if (x >= last.right) {
    return columns.length - 1;
  }
  for (const [index, one] of columns.entries()) {
    if (isInside(x, one)) {
      return index;
    }
    const near = nearerInGap(x, one, columns[index + 1], index);
    if (near !== -1) {
      return near;
    }
  }
  return 0;
}

export const minuteAt = (y: number, grid: Grid): number =>
  grid.from + ((y - grid.top) / grid.hourPx) * 60;

export function draggedTo(
  held: Spot,
  pulled: { readonly minute: number; readonly grabbed: number; readonly target: Target },
  shown: Span,
): Spot {
  const raw = pulled.minute - pulled.grabbed;
  const wanted = Math.abs(raw - held.start) < HALF_QUARTER ? held.start : snapped(raw);
  const earliest = Math.max(0, ceilQuarter(shown.from));
  const pastMidnight = held.start + held.minutes > LAST_MINUTE;
  const latest = Math.min(
    quarterBefore(shown.to),
    pastMidnight ? held.start : LAST_MINUTE - held.minutes,
  );
  const start = Math.min(Math.max(wanted, earliest), latest);
  return {
    day: pulled.target.day,
    start,
    minutes: held.minutes,
    who: pulled.target.who !== undefined ? pulled.target.who : held.who,
    room: pulled.target.room !== undefined ? pulled.target.room : held.room,
  };
}

export function stretchedTo(held: Spot, minute: number): Spot {
  const oldEnd = held.start + held.minutes;
  if (Math.abs(minute - oldEnd) < HALF_QUARTER) {
    return held;
  }
  const least = Math.min(held.minutes, QUARTER);
  const earliestEnd = held.start + least;
  const latestEnd = oldEnd > LAST_MINUTE ? oldEnd : LAST_MINUTE;
  const end = Math.max(earliestEnd, Math.min(latestEnd, snapped(minute)));
  return { ...held, minutes: end - held.start };
}

export function pulledSpan(
  fromMinute: number,
  toMinute: number,
): { readonly start: number; readonly minutes: number } {
  const first = Math.max(0, Math.min(LAST_MINUTE, floorQuarter(Math.min(fromMinute, toMinute))));
  const last = Math.max(0, Math.min(LAST_MINUTE, snapped(Math.max(fromMinute, toMinute))));
  if (last - first >= QUARTER) {
    return { start: first, minutes: last - first };
  }
  const end = Math.min(LAST_MINUTE, first + QUARTER);
  const start = Math.max(0, end - QUARTER);
  return { start, minutes: end - start };
}

export const halfHourAt = (minute: number): number =>
  Math.min(LAST_HALF, Math.max(0, Math.floor(minute / 30) * 30));

const monthStep = (arrow: Arrow, isShift: boolean): Step | undefined => {
  if (isShift) {
    return undefined;
  }
  switch (arrow) {
    case 'ArrowLeft':
      return { kind: 'across', by: -1 };
    case 'ArrowRight':
      return { kind: 'across', by: 1 };
    case 'ArrowUp':
      return { kind: 'week', by: -1 };
    case 'ArrowDown':
      return { kind: 'week', by: 1 };
  }
};

const hourStep = (arrow: Arrow, isShift: boolean): Step | undefined => {
  switch (arrow) {
    case 'ArrowUp':
      return isShift ? { kind: 'length', by: -1 } : { kind: 'time', by: -1 };
    case 'ArrowDown':
      return isShift ? { kind: 'length', by: 1 } : { kind: 'time', by: 1 };
    case 'ArrowLeft':
      return isShift ? undefined : { kind: 'across', by: -1 };
    case 'ArrowRight':
      return isShift ? undefined : { kind: 'across', by: 1 };
  }
};

export const stepOf = (arrow: Arrow, isShift: boolean, isMonth: boolean): Step | undefined =>
  isMonth ? monthStep(arrow, isShift) : hourStep(arrow, isShift);

function stepTime(spot: Spot, by: 1 | -1): Spot {
  if (by === -1) {
    return { ...spot, start: Math.max(0, quarterBefore(spot.start)) };
  }
  const start = floorQuarter(spot.start) + QUARTER;
  return start + spot.minutes > LAST_MINUTE ? spot : { ...spot, start };
}

function stepLength(spot: Spot, by: 1 | -1): Spot {
  const end = spot.start + spot.minutes;
  const wanted = by === 1 ? floorQuarter(end) + QUARTER : quarterBefore(end);
  if (wanted > LAST_MINUTE || wanted - spot.start < QUARTER) {
    return spot;
  }
  return { ...spot, minutes: wanted - spot.start };
}

const namesWhoOrRoom = (target: Target): boolean =>
  target.who !== undefined || target.room !== undefined;

const matchingTarget = (spot: Spot, target: Target): boolean =>
  (target.who === undefined || target.who === spot.who) &&
  (target.room === undefined || target.room === spot.room);

const acrossTo = (spot: Spot, target: Target, day: string): Spot => ({
  ...spot,
  day,
  who: target.who !== undefined ? target.who : spot.who,
  room: target.room !== undefined ? target.room : spot.room,
});

function acrossStep(spot: Spot, by: 1 | -1, targets: readonly Target[]): Spot {
  if (!targets.some(namesWhoOrRoom)) {
    return { ...spot, day: later(spot.day, by) };
  }
  const at = targets.findIndex((one) => matchingTarget(spot, one));
  if (at === -1) {
    const target = by === 1 ? targets[0] : targets.at(-1);
    return target === undefined ? spot : acrossTo(spot, target, spot.day);
  }
  const next = targets[at + by];
  if (next !== undefined) {
    return acrossTo(spot, next, spot.day);
  }
  const wrapped = by === 1 ? targets[0] : targets.at(-1);
  return wrapped === undefined ? spot : acrossTo(spot, wrapped, later(spot.day, by));
}

export function stepped(spot: Spot, step: Step, targets: readonly Target[]): Spot {
  switch (step.kind) {
    case 'time':
      return stepTime(spot, step.by);
    case 'length':
      return stepLength(spot, step.by);
    case 'week':
      return { ...spot, day: later(spot.day, 7 * step.by) };
    case 'across':
      return acrossStep(spot, step.by, targets);
  }
}
