import { expect, it } from 'vitest';
import { minutesOf } from './day-grid.ts';
import { later, placeInWeek } from './days.ts';
import {
  blockAt,
  freeOn,
  isSameHours,
  notFreeOn,
  withHours,
  type Counts,
  type FreeBlock,
  type HoursChange,
} from './free-hours.ts';
import type { OpenLine } from './open-hours.ts';

// 2027-01-05 is a Tuesday, weekday 1.
const TUESDAY = '2027-01-05';
const WEDNESDAY = '2027-01-06';
const THURSDAY = '2027-01-07';
const MONDAY = '2027-01-11';
const NEXT_TUESDAY = '2027-01-12';
const WEEK_START = '2027-01-04';

const every = (weekday: number, from: string, until: string, open = true): OpenLine => ({
  on: { type: 'every', weekday },
  from,
  until,
  open,
});

const only = (day: string, from: string, until: string, open = true): OpenLine => ({
  on: { type: 'only', day },
  from,
  until,
  open,
});

const minute = (time: string): number => minutesOf(time);

const endMinute = (time: string): number => {
  const at = minutesOf(time);
  return at === 0 ? 1440 : at;
};

const block = (day: string, from: string, until: string, counts: Counts): FreeBlock => ({
  day,
  from: minute(from),
  to: endMinute(until),
  counts,
});

const spanOf = (from: string, until: string) => ({
  from: minute(from),
  to: endMinute(until),
});

interface TestSpan {
  readonly from: number;
  readonly to: number;
}

const freeSpans = (lines: readonly OpenLine[], day: string): readonly TestSpan[] =>
  freeOn(lines, day).map((one) => ({ from: one.from, to: one.to }));

const joinedSpans = (spans: readonly TestSpan[]): readonly TestSpan[] => {
  const sorted = [...spans].sort((a, b) => a.from - b.from || a.to - b.to);
  const joined: TestSpan[] = [];
  for (const one of sorted) {
    const last = joined.at(-1);
    if (last === undefined) {
      joined.push({ from: one.from, to: one.to });
    } else if (one.from <= last.to) {
      joined.splice(joined.length - 1, 1, { from: last.from, to: Math.max(last.to, one.to) });
    } else {
      joined.push({ from: one.from, to: one.to });
    }
  }
  return joined;
};

it('joins lines that touch or overlap into one free block', () => {
  const lines = [
    every(1, '09:00', '11:00'),
    only(TUESDAY, '10:00', '12:00'),
    every(1, '12:00', '13:00'),
  ];
  expect(freeOn(lines, TUESDAY)).toEqual([block(TUESDAY, '09:00', '13:00', 'only')]);
  expect(freeOn([every(1, '09:00', '11:00'), every(1, '11:00', '12:00')], TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '12:00', 'every'),
  ]);
});

it('takes closed lines out of open weekly and single lines', () => {
  const lines = [
    every(1, '09:00', '17:00'),
    only(TUESDAY, '12:00', '13:00', false),
    only(TUESDAY, '18:00', '20:00'),
    only(TUESDAY, '18:30', '19:00', false),
  ];
  expect(freeOn(lines, TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '12:00', 'only'),
    block(TUESDAY, '13:00', '17:00', 'only'),
    block(TUESDAY, '18:00', '18:30', 'only'),
    block(TUESDAY, '19:00', '20:00', 'only'),
  ]);
});

it('tells every and only apart by the usual week on that weekday', () => {
  const weekly = [every(1, '09:00', '12:00')];
  expect(freeOn(weekly, TUESDAY)).toEqual([block(TUESDAY, '09:00', '12:00', 'every')]);
  expect(freeOn(weekly, NEXT_TUESDAY)).toEqual([block(NEXT_TUESDAY, '09:00', '12:00', 'every')]);
  expect(freeOn(weekly, WEDNESDAY)).toEqual([]);
  expect(freeOn([only(TUESDAY, '09:00', '12:00')], TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '12:00', 'only'),
  ]);
  expect(freeOn([every(1, '09:00', '12:00'), only(TUESDAY, '12:00', '13:00')], TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '13:00', 'only'),
  ]);
});

it('reads midnight as the end of the day and writes it as midnight', () => {
  expect(freeOn([every(1, '20:00', '00:00')], TUESDAY)).toEqual([
    block(TUESDAY, '20:00', '00:00', 'every'),
  ]);
  expect(freeOn([every(1, '00:00', '00:00')], TUESDAY)).toEqual([
    block(TUESDAY, '00:00', '00:00', 'every'),
  ]);
  const changed = withHours([every(1, '09:00', '12:00')], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: { day: TUESDAY, from: 20 * 60, to: 1440 },
    counts: 'every',
  });
  expect(changed).toEqual([every(1, '20:00', '00:00')]);
});

it('changes only one day to 10-13 around the weekly hours and back', () => {
  const weekly = [every(1, '09:00', '12:00')];
  const change: HoursChange = {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: { day: TUESDAY, from: 10 * 60, to: 13 * 60 },
    counts: 'only',
  };
  const changed = withHours(weekly, change);
  expect(changed).toHaveLength(3);
  expect(changed).toContain(weekly[0]);
  expect(changed).toEqual(
    expect.arrayContaining([
      only(TUESDAY, '09:00', '10:00', false),
      only(TUESDAY, '12:00', '13:00'),
    ]),
  );
  expect(freeOn(changed, TUESDAY)).toEqual([block(TUESDAY, '10:00', '13:00', 'only')]);
  const back = withHours(changed, {
    was: block(TUESDAY, '10:00', '13:00', 'only'),
    now: { day: TUESDAY, from: 9 * 60, to: 12 * 60 },
    counts: 'only',
  });
  expect(back).toEqual(weekly);
  expect(back).toContain(weekly[0]);
  expect(freeOn(back, TUESDAY)).toEqual([block(TUESDAY, '09:00', '12:00', 'every')]);
});

it('makes a day block part of the usual week and clears that day lines', () => {
  const lines = [every(1, '09:00', '17:00'), only(TUESDAY, '12:00', '13:00', false)];
  expect(freeOn(lines, TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '12:00', 'only'),
    block(TUESDAY, '13:00', '17:00', 'only'),
  ]);
  const changed = withHours(lines, {
    was: block(TUESDAY, '09:00', '12:00', 'only'),
    now: { day: TUESDAY, from: 9 * 60, to: 12 * 60 },
    counts: 'every',
  });
  expect(changed).toHaveLength(2);
  expect(changed).toEqual(
    expect.arrayContaining([every(1, '09:00', '12:00'), every(1, '13:00', '17:00')]),
  );
  expect(changed.some((line) => line.on.type === 'only')).toBe(false);
  expect(freeOn(changed, TUESDAY)).toEqual([
    block(TUESDAY, '09:00', '12:00', 'every'),
    block(TUESDAY, '13:00', '17:00', 'every'),
  ]);
});

it('makes an only block the usual week when it becomes every', () => {
  const lines = [
    every(1, '09:00', '12:00'),
    only(TUESDAY, '09:00', '10:00', false),
    only(TUESDAY, '12:00', '13:00'),
  ];
  expect(freeOn(lines, TUESDAY)).toEqual([block(TUESDAY, '10:00', '13:00', 'only')]);
  const changed = withHours(lines, {
    was: block(TUESDAY, '10:00', '13:00', 'only'),
    now: { day: TUESDAY, from: 10 * 60, to: 13 * 60 },
    counts: 'every',
  });
  expect(changed).toEqual([every(1, '10:00', '13:00')]);
  expect(freeOn(changed, TUESDAY)).toEqual([block(TUESDAY, '10:00', '13:00', 'every')]);
});

it('moves a weekly block to another weekday and keeps every other line the same', () => {
  const weekly = every(1, '09:00', '12:00');
  const otherWeekday = every(2, '14:00', '16:00');
  const otherSingle = only(THURSDAY, '09:00', '10:00');
  const changed = withHours([weekly, otherWeekday, otherSingle], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: { day: WEDNESDAY, from: 9 * 60, to: 12 * 60 },
    counts: 'every',
  });
  expect(changed).toContain(otherWeekday);
  expect(changed).toContain(otherSingle);
  expect(freeOn(changed, TUESDAY)).toEqual([]);
  expect(freeOn(changed, NEXT_TUESDAY)).toEqual([]);
  expect(freeOn(changed, WEDNESDAY)).toEqual([
    block(WEDNESDAY, '09:00', '12:00', 'every'),
    block(WEDNESDAY, '14:00', '16:00', 'every'),
  ]);
});

it('moves an only block to another day without touching the weekly lines', () => {
  const weekly = every(1, '09:00', '12:00');
  const lines = [weekly, only(TUESDAY, '13:00', '15:00')];
  const changed = withHours(lines, {
    was: block(TUESDAY, '13:00', '15:00', 'only'),
    now: { day: WEDNESDAY, from: 13 * 60, to: 15 * 60 },
    counts: 'only',
  });
  expect(changed).toContain(weekly);
  expect(changed.filter((line) => line.on.type === 'every')).toEqual([weekly]);
  expect(freeOn(changed, TUESDAY)).toEqual([block(TUESDAY, '09:00', '12:00', 'every')]);
  expect(freeOn(changed, WEDNESDAY)).toEqual([block(WEDNESDAY, '13:00', '15:00', 'only')]);
  expect(freeOn(changed, NEXT_TUESDAY)).toEqual([block(NEXT_TUESDAY, '09:00', '12:00', 'every')]);
});

it('removes a weekly block for one day only and leaves the other weeks', () => {
  const weekly = every(1, '09:00', '12:00');
  const changed = withHours([weekly], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: undefined,
    counts: 'only',
  });
  expect(changed).toEqual([weekly, only(TUESDAY, '09:00', '12:00', false)]);
  expect(changed).toContain(weekly);
  expect(freeOn(changed, TUESDAY)).toEqual([]);
  expect(freeOn(changed, NEXT_TUESDAY)).toEqual([block(NEXT_TUESDAY, '09:00', '12:00', 'every')]);
});

it('removes a weekly block for every week', () => {
  const other = every(2, '09:00', '10:00');
  const changed = withHours([every(1, '09:00', '12:00'), other], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: undefined,
    counts: 'every',
  });
  expect(changed).toEqual([other]);
  expect(changed).toContain(other);
  expect(freeOn(changed, TUESDAY)).toEqual([]);
  expect(freeOn(changed, NEXT_TUESDAY)).toEqual([]);
});

it('keeps a whole closed day when another day changes', () => {
  const closedDay = only(WEDNESDAY, '00:00', '00:00', false);
  const changed = withHours([every(1, '09:00', '12:00'), closedDay], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: { day: TUESDAY, from: 10 * 60, to: 11 * 60 },
    counts: 'only',
  });
  expect(changed).toContain(closedDay);
  expect(freeOn(changed, WEDNESDAY)).toEqual([]);
});

it('cuts a whole closed day when only hours go in on it', () => {
  const closedDay = only(WEDNESDAY, '00:00', '00:00', false);
  const changed = withHours([closedDay], {
    was: undefined,
    now: { day: WEDNESDAY, from: 9 * 60, to: 12 * 60 },
    counts: 'only',
  });
  expect(changed).toEqual([
    only(WEDNESDAY, '00:00', '09:00', false),
    only(WEDNESDAY, '12:00', '00:00', false),
    only(WEDNESDAY, '09:00', '12:00'),
  ]);
  expect(freeOn(changed, WEDNESDAY)).toEqual([block(WEDNESDAY, '09:00', '12:00', 'only')]);
});

it('joins a new block with the block it lands over', () => {
  const lines = [every(1, '09:00', '12:00'), only(TUESDAY, '14:00', '16:00')];
  const changed = withHours(lines, {
    was: undefined,
    now: { day: TUESDAY, from: 11 * 60, to: 15 * 60 },
    counts: 'only',
  });
  expect(freeOn(changed, TUESDAY)).toEqual([block(TUESDAY, '09:00', '16:00', 'only')]);
});

it('keeps lines of other weekdays and other single days', () => {
  const keep = [
    every(0, '08:00', '09:00'),
    every(2, '10:00', '11:00'),
    only(THURSDAY, '12:00', '13:00'),
    only('2027-01-20', '14:00', '15:00'),
  ];
  const changed = withHours([every(1, '09:00', '12:00'), ...keep], {
    was: block(TUESDAY, '09:00', '12:00', 'every'),
    now: { day: '2027-01-08', from: 9 * 60, to: 10 * 60 },
    counts: 'every',
  });
  for (const line of keep) {
    expect(changed).toContain(line);
  }
});

it('says the whole shown span is not free when there are no lines at all', () => {
  expect(notFreeOn([], TUESDAY, spanOf('08:00', '18:00'))).toEqual([spanOf('08:00', '18:00')]);
  expect(notFreeOn([], TUESDAY, spanOf('09:00', '09:00'))).toEqual([]);
});

it('finds what of the shown span is not free, also at and beyond its edges', () => {
  const lines = [
    every(1, '06:00', '09:00'),
    every(1, '17:00', '20:00'),
    every(1, '21:00', '23:00'),
  ];
  expect(notFreeOn(lines, TUESDAY, spanOf('08:00', '18:00'))).toEqual([spanOf('09:00', '17:00')]);
  expect(notFreeOn(lines, TUESDAY, spanOf('06:00', '09:00'))).toEqual([]);
  expect(notFreeOn([every(1, '20:00', '22:00')], TUESDAY, spanOf('08:00', '09:00'))).toEqual([
    spanOf('08:00', '09:00'),
  ]);
});

it('finds the block at a minute, from its start until before its end', () => {
  const lines = [every(1, '09:00', '12:00')];
  expect(blockAt(lines, TUESDAY, 8 * 60 + 59)).toBeUndefined();
  expect(blockAt(lines, TUESDAY, 9 * 60)).toEqual(block(TUESDAY, '09:00', '12:00', 'every'));
  expect(blockAt(lines, TUESDAY, 12 * 60 - 1)).toEqual(block(TUESDAY, '09:00', '12:00', 'every'));
  expect(blockAt(lines, TUESDAY, 12 * 60)).toBeUndefined();
});

it('tells when two sets of lines are the same hours, ignoring order and duplicates', () => {
  const a = [every(1, '09:00', '12:00'), only(TUESDAY, '09:00', '12:00:00', false)];
  const b = [
    only(TUESDAY, '09:00:00', '12:00', false),
    every(1, '09:00:00', '12:00:00'),
    every(1, '09:00', '12:00'),
  ];
  expect(isSameHours(a, b, '2027-01-01')).toBe(true);
  expect(isSameHours(a, a.slice(0, 1), '2027-01-01')).toBe(false);
  expect(
    isSameHours(
      [only(TUESDAY, '09:00', '10:00')],
      [only(TUESDAY, '09:00', '10:00', false)],
      TUESDAY,
    ),
  ).toBe(false);
});

it('drops single days before today when comparing hours', () => {
  const before = [only('2027-01-04', '09:00', '12:00')];
  const today = [only(TUESDAY, '09:00', '12:00')];
  expect(isSameHours(before, [], TUESDAY)).toBe(true);
  expect(isSameHours(before, [], '2027-01-04')).toBe(false);
  expect(isSameHours(today, [], TUESDAY)).toBe(false);
  expect(isSameHours([], today, WEDNESDAY)).toBe(true);
});

const nextDays = (day: string): readonly string[] => {
  const days: string[] = [];
  for (let offset = 0; offset < 21; offset += 1) {
    days.push(later(day, offset));
  }
  return days;
};

const hoursOfDay = (): readonly number[] => Array.from({ length: 25 }, (_, hour) => hour * 60);

const wasOptions = (
  lines: readonly OpenLine[],
  day: string,
): readonly (FreeBlock | undefined)[] => [undefined, ...freeOn(lines, day)];

function checkOnlyChange(
  base: readonly OpenLine[],
  day: string,
  was: FreeBlock | undefined,
  now: TestSpan,
): void {
  const result = withHours(base, { was, now: { day, ...now }, counts: 'only' });
  const before = freeSpans(base, day);
  const kept =
    was === undefined ? before : before.filter((one) => one.from !== was.from || one.to !== was.to);
  expect(freeSpans(result, day)).toEqual(joinedSpans([...kept, now]));
  const others = nextDays(day).filter((other) => other !== day);
  for (const other of others) {
    expect(freeSpans(result, other)).toEqual(freeSpans(base, other));
  }
}

function checkEveryChange(
  base: readonly OpenLine[],
  was: FreeBlock | undefined,
  now: { readonly day: string; readonly from: number; readonly to: number },
): void {
  const result = withHours(base, { was, now, counts: 'every' });
  const blocks = freeOn(result, now.day);
  expect(blocks.some((one) => one.from <= now.from && now.to <= one.to)).toBe(true);
  expect(result.some((line) => !line.open && line.on.type === 'every')).toBe(false);
  const affected = new Set<number>([placeInWeek(now.day)]);
  if (was !== undefined) {
    affected.add(placeInWeek(was.day));
  }
  for (const day of nextDays(WEEK_START)) {
    if (!affected.has(placeInWeek(day))) {
      expect(freeSpans(result, day)).toEqual(freeSpans(base, day));
    }
  }
}

function checkOnlyLoops(
  base: readonly OpenLine[],
  day: string,
  was: FreeBlock | undefined,
  hours: readonly number[],
): void {
  for (const start of hours) {
    const ends = hours.filter((to) => to > start);
    for (const to of ends) {
      checkOnlyChange(base, day, was, { from: start, to });
    }
  }
}

function checkEveryLoops(
  base: readonly OpenLine[],
  was: FreeBlock | undefined,
  nowDay: string,
  hours: readonly number[],
): void {
  for (const start of hours) {
    const ends = hours.filter((to) => to > start);
    for (const to of ends) {
      checkEveryChange(base, was, { day: nowDay, from: start, to });
    }
  }
}

it('holds over many day and week changes made by the hour', () => {
  const base: readonly OpenLine[] = [
    every(1, '09:00', '17:00'),
    only(TUESDAY, '12:00', '13:00', false),
    every(3, '09:00', '12:00'),
    only(THURSDAY, '09:00', '10:00', false),
    only(MONDAY, '09:00', '12:00'),
    only(WEDNESDAY, '00:00', '00:00', false),
  ];
  const hours = hoursOfDay();
  for (const day of [TUESDAY, THURSDAY, MONDAY]) {
    for (const was of wasOptions(base, day)) {
      checkOnlyLoops(base, day, was, hours);
    }
  }
  const moves = [
    { wasDay: TUESDAY, nowDay: TUESDAY },
    { wasDay: TUESDAY, nowDay: WEDNESDAY },
    { wasDay: THURSDAY, nowDay: TUESDAY },
    { wasDay: MONDAY, nowDay: THURSDAY },
  ];
  for (const move of moves) {
    for (const was of wasOptions(base, move.wasDay)) {
      checkEveryLoops(base, was, move.nowDay, hours);
    }
  }
});
