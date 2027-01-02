import { placeInWeek } from './days.ts';
import { minutesOf } from './day-grid.ts';

export interface OpenLine {
  readonly on:
    | { readonly type: 'every'; readonly weekday: number }
    | { readonly type: 'only'; readonly day: string };
  readonly from: string;
  readonly until: string;
  readonly open: boolean;
}

interface Placed {
  readonly from: number;
  readonly to: number;
}

const LAST_MINUTE = 1440;

const endOf = (time: string, isEnd: boolean): number => {
  const minute = minutesOf(time);
  return isEnd && minute === 0 ? LAST_MINUTE : minute;
};

const appliesOn = (line: OpenLine, day: string): boolean =>
  line.on.type === 'every' ? line.on.weekday === placeInWeek(day) : line.on.day === day;

const placed = (line: OpenLine): Placed => ({
  from: endOf(line.from, false),
  to: endOf(line.until, true),
});

function covers(open: readonly Placed[], start: number, end: number): boolean {
  const sorted = [...open].sort((a, b) => a.from - b.from || a.to - b.to);
  let from = -Infinity;
  let to = -Infinity;
  for (const one of sorted) {
    if (one.from > to) {
      if (from <= start && end <= to) {
        return true;
      }
      from = one.from;
      to = one.to;
    } else {
      to = Math.max(to, one.to);
    }
  }
  return from <= start && end <= to;
}

export function isOpenThen(
  lines: readonly OpenLine[],
  at: { readonly day: string; readonly start: number; readonly minutes: number },
): boolean {
  const today = lines.filter((line) => appliesOn(line, at.day));
  const start = at.start;
  const end = start + at.minutes;
  const closed = today.filter((line) => !line.open).map(placed);
  if (closed.some((one) => one.to > one.from && one.from < end && start < one.to)) {
    return false;
  }
  const open = today
    .filter((line) => line.open)
    .map(placed)
    .filter((one) => one.to > one.from);
  return covers(open, start, end);
}
