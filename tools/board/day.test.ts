import { describe, expect, it } from 'vitest';
import {
  DAY_MS,
  checkWords,
  dayName,
  daySignature,
  dayStart,
  dayTimeLabel,
  groupByMinute,
  inLast24,
  last24,
  localTime,
  minuteKey,
  sinceLabel,
  stripV01,
} from './page/day.js';
import type { DayBoard, DayPiece } from './page/day.js';

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

describe('the last 24 hours', () => {
  const now = Date.parse('2026-03-01T12:00:00Z');
  const iso = (ms: number): string => new Date(ms).toISOString();

  it('keeps pieces from the last 24 hours, including the edge, and not the future', () => {
    expect(inLast24(iso(now), now)).toBe(true);
    expect(inLast24(iso(now - DAY_MS), now)).toBe(true);
    expect(inLast24(iso(now - DAY_MS - 1), now)).toBe(false);
    expect(inLast24(iso(now + 1), now)).toBe(false);
    expect(inLast24('not a date', now)).toBe(false);
    const pieces = [
      { at: iso(now - DAY_MS), number: 1 },
      { at: iso(now - DAY_MS - 1), number: 2 },
      { at: iso(now - 1000), number: 3 },
    ];
    expect(last24(pieces, now)).toEqual([pieces[0], pieces[2]]);
    expect(last24(undefined, now)).toEqual([]);
  });
});

describe('grouping by minute', () => {
  it('puts pieces in the same minute together and keeps their order', () => {
    const pieces = [
      { at: '2026-01-01T10:15:05Z', number: 1 },
      { at: '2026-01-01T10:15:55Z', number: 2 },
      { at: '2026-01-01T10:16:00Z', number: 3 },
      { at: '2026-01-01T10:16:30Z', number: 4 },
    ];
    const groups = groupByMinute(pieces);
    expect(groups.map((group) => group.pieces.map((piece) => piece.number))).toEqual([
      [1, 2],
      [3, 4],
    ]);
    expect(groups[0]?.at).toBe('2026-01-01T10:15:05Z');
    expect(minuteKey('2026-01-01T10:15:05Z')).toBe(minuteKey('2026-01-01T10:15:55Z'));
    expect(minuteKey('2026-01-01T10:15:55Z')).not.toBe(minuteKey('2026-01-01T10:16:00Z'));
  });
});

describe('check words', () => {
  it('names one, two or more checks', () => {
    expect(checkWords(undefined)).toBe('');
    expect(checkWords([])).toBe('');
    expect(checkWords([8])).toBe('check 8');
    expect(checkWords([3, 4])).toBe('checks 3 and 4');
    expect(checkWords([3, 4, 8])).toBe('checks 3, 4 and 8');
  });
});

describe('titles', () => {
  it('drops a leading v0.1 and capitalises the first letter', () => {
    expect(stripV01('v0.1: fix the thing')).toBe('Fix the thing');
    expect(stripV01('v0.1: Payment box')).toBe('Payment box');
    expect(stripV01('Payment box')).toBe('Payment box');
    expect(stripV01('v0.1: 123')).toBe('123');
    expect(stripV01('v0.1: ')).toBe('');
  });
});

describe('midnight and yesterday', () => {
  it('names today, yesterday and older days in local time', () => {
    const now = new Date(2026, 2, 1, 0, 30, 0).getTime();
    const late = new Date(2026, 1, 28, 23, 45, 0);
    expect(dayName(late.getTime(), now)).toBe('Yesterday');
    expect(dayTimeLabel(late.getTime(), now)).toBe(`Yesterday, ${localTime(late.getTime())}`);
    expect(sinceLabel(late.getTime(), now)).toBe(
      `${WEEKDAYS[late.getDay()]} 28 Feb, ${localTime(late.getTime())}`,
    );
    const same = new Date(2026, 2, 1, 0, 10, 0);
    expect(dayName(same.getTime(), now)).toBe('Today');
    expect(dayTimeLabel(same.getTime(), now)).toBe(`Today, ${localTime(same.getTime())}`);
    expect(sinceLabel(same.getTime(), now)).toBe(localTime(same.getTime()));
    const older = new Date(2026, 1, 27, 12, 0, 0);
    expect(dayName(older.getTime(), now)).toBe(`${WEEKDAYS[older.getDay()]} 27 Feb`);
    const midnight = new Date(2026, 2, 1, 0, 0, 0).getTime();
    expect(dayName(midnight - 1, midnight)).toBe('Yesterday');
    expect(dayName(midnight, midnight)).toBe('Today');
    expect(new Date(dayStart(now)).getHours()).toBe(0);
    expect(new Date(dayStart(now)).getMinutes()).toBe(0);
  });
});

describe('day signature', () => {
  const now = Date.parse('2026-03-01T12:00:00Z');
  const piece: DayPiece = {
    kind: 'issue',
    number: 1,
    at: new Date(now - 1000).toISOString(),
  };
  const empty: DayBoard = { finished: [], opened: [], started: [] };

  it('changes with the pieces in each list and when one falls out of the day', () => {
    const started = daySignature({ ...empty, started: [piece] }, now);
    expect(daySignature({ ...empty, started: [piece] }, now)).toBe(started);
    expect(daySignature({ ...empty, finished: [piece] }, now)).not.toBe(started);
    expect(daySignature({ ...empty, opened: [piece] }, now)).not.toBe(started);
    expect(daySignature({ ...empty, started: [piece] }, now + DAY_MS)).not.toBe(started);
  });

  it('changes at local midnight', () => {
    const before = new Date(2026, 2, 1, 23, 59, 0).getTime();
    const after = new Date(2026, 2, 2, 0, 1, 0).getTime();
    const late: DayPiece = {
      kind: 'pull',
      number: 2,
      at: new Date(before).toISOString(),
    };
    expect(daySignature({ ...empty, started: [late] }, before)).not.toBe(
      daySignature({ ...empty, started: [late] }, after),
    );
  });
});
