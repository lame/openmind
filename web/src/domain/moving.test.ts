import { expect, it } from 'vitest';
import type { Arrow } from './arrows.ts';
import { minutesOf } from './day-grid.ts';
import {
  clockAt,
  columnAt,
  draggedTo,
  emailsWait,
  halfHourAt,
  isSameSpot,
  minuteAt,
  pulledSpan,
  stepOf,
  stepped,
  stretchedTo,
  type Spot,
  type Step,
  type Target,
} from './moving.ts';

const DAY = '2027-01-05';

const spot = (
  day: string,
  start: number,
  minutes: number,
  ...whoRoom: [who?: string | null, room?: string | null]
): Spot => {
  const [who = null, room = null] = whoRoom;
  return { day, start, minutes, who, room };
};

const noRoom = (minute: number, grabbed: number, target: Target) => ({ minute, grabbed, target });

it('writes a minute of the day as a clock', () => {
  expect(clockAt(0)).toBe('00:00');
  expect(clockAt(minutesOf('09:05'))).toBe('09:05');
  expect(clockAt(minutesOf('23:45'))).toBe('23:45');
  expect(clockAt(1440)).toBe('24:00');
});

it('waits for emails unless the session starts within eleven minutes', () => {
  const now = new Date('2027-01-05T14:00:00Z');
  expect(emailsWait(now, new Date('2027-01-05T14:11:01Z'))).toBe(true);
  expect(emailsWait(now, new Date('2027-01-05T14:11:00Z'))).toBe(false);
  expect(emailsWait(now, new Date('2027-01-05T14:05:00Z'))).toBe(false);
  expect(emailsWait(now, new Date('2027-01-05T14:30:00Z'))).toBe(true);
});

it('takes two spots as the same only when every part is the same', () => {
  const one = spot(DAY, 570, 60, 'ana', 'r1');
  expect(isSameSpot(one, { ...one })).toBe(true);
  expect(isSameSpot(one, { ...one, day: '2027-01-06' })).toBe(false);
  expect(isSameSpot(one, { ...one, start: 555 })).toBe(false);
  expect(isSameSpot(one, { ...one, minutes: 30 })).toBe(false);
  expect(isSameSpot(one, { ...one, who: 'bo' })).toBe(false);
  expect(isSameSpot(one, { ...one, room: null })).toBe(false);
});

it('finds the column under a point, its nearest edge outside, and no column in an empty list', () => {
  const columns = [
    { left: 0, right: 100 },
    { left: 120, right: 220 },
    { left: 240, right: 340 },
  ];
  expect(columnAt(50, columns)).toBe(0);
  expect(columnAt(-10, columns)).toBe(0);
  expect(columnAt(105, columns)).toBe(0);
  expect(columnAt(115, columns)).toBe(1);
  expect(columnAt(500, columns)).toBe(2);
  expect(columnAt(0, [])).toBe(-1);
});

it('reads a height on the screen as the unrounded minute where it stands', () => {
  const grid = { top: 100, hourPx: 60, from: minutesOf('07:00') };
  expect(minuteAt(100, grid)).toBe(minutesOf('07:00'));
  expect(minuteAt(160, grid)).toBe(minutesOf('08:00'));
  expect(minuteAt(110, grid)).toBe(minutesOf('07:10'));
  expect(minuteAt(30, { top: 0, hourPx: 80, from: minutesOf('09:00') })).toBe(
    minutesOf('09:00') + 22.5,
  );
});

it('snaps a dragged start to the nearest quarter hour once it leaves the old start', () => {
  const held = spot(DAY, minutesOf('09:10'), 60);
  const target: Target = { day: DAY };
  const shown = { from: minutesOf('07:00'), to: minutesOf('21:00') };
  expect(draggedTo(held, noRoom(minutesOf('09:22'), 0, target), shown).start).toBe(
    minutesOf('09:15'),
  );
  expect(draggedTo(held, noRoom(minutesOf('09:23'), 0, target), shown).start).toBe(
    minutesOf('09:30'),
  );
  expect(draggedTo(held, noRoom(minutesOf('09:02'), 0, target), shown).start).toBe(
    minutesOf('09:00'),
  );
  expect(draggedTo(held, noRoom(minutesOf('09:30'), 10, target), shown).start).toBe(
    minutesOf('09:15'),
  );
});

it('snaps exactly seven and a half minutes away instead of keeping the old start', () => {
  const held = spot(DAY, minutesOf('09:10'), 60);
  const target: Target = { day: DAY };
  const shown = { from: minutesOf('07:00'), to: minutesOf('21:00') };
  expect(draggedTo(held, noRoom(minutesOf('09:10') + 7.5, 0, target), shown).start).toBe(
    minutesOf('09:15'),
  );
  expect(draggedTo(held, noRoom(minutesOf('09:10') - 7.5, 0, target), shown).start).toBe(
    minutesOf('09:00'),
  );
  expect(draggedTo(held, noRoom(minutesOf('09:17'), 0, target), shown).start).toBe(
    minutesOf('09:10'),
  );
});

it('keeps 9:10 exactly when only the day changes', () => {
  const held = spot(DAY, minutesOf('09:10'), 60, 'ana', 'r1');
  const moved = draggedTo(held, noRoom(minutesOf('09:20'), 10, { day: '2027-01-06' }), {
    from: minutesOf('07:00'),
    to: minutesOf('21:00'),
  });
  expect(moved.start).toBe(minutesOf('09:10'));
  expect(moved.day).toBe('2027-01-06');
  expect(moved.minutes).toBe(60);
  expect(moved.who).toBe('ana');
  expect(moved.room).toBe('r1');
});

it('takes the day, teacher and room that the target names and keeps the rest', () => {
  const held = spot(DAY, minutesOf('09:10'), 60, 'ana', 'r1');
  const shown = { from: minutesOf('07:00'), to: minutesOf('21:00') };
  const moved = draggedTo(
    held,
    noRoom(minutesOf('09:20'), 10, { day: '2027-01-06', who: 'bo' }),
    shown,
  );
  expect(moved.day).toBe('2027-01-06');
  expect(moved.who).toBe('bo');
  expect(moved.room).toBe('r1');
  const cleared = draggedTo(
    held,
    noRoom(minutesOf('09:20'), 10, { day: DAY, who: null, room: 'r2' }),
    shown,
  );
  expect(cleared.who).toBeNull();
  expect(cleared.room).toBe('r2');
});

it('keeps a dragged start between the shown edges', () => {
  const held = spot(DAY, minutesOf('09:10'), 60);
  const target: Target = { day: DAY };
  const shown = { from: minutesOf('07:00'), to: minutesOf('21:00') };
  expect(draggedTo(held, noRoom(minutesOf('06:00'), 0, target), shown).start).toBe(
    minutesOf('07:00'),
  );
  expect(draggedTo(held, noRoom(minutesOf('21:30'), 0, target), shown).start).toBe(
    minutesOf('20:45'),
  );
  const odd = { from: minutesOf('07:05'), to: minutesOf('21:05') };
  expect(draggedTo(held, noRoom(minutesOf('06:00'), 0, target), odd).start).toBe(
    minutesOf('07:15'),
  );
  expect(draggedTo(held, noRoom(minutesOf('21:30'), 0, target), odd).start).toBe(
    minutesOf('21:00'),
  );
});

it('will not let a session that ended by midnight start so late that it ends past it', () => {
  const held = spot(DAY, minutesOf('22:00'), 90);
  const moved = draggedTo(held, noRoom(minutesOf('23:30'), 0, { day: DAY }), {
    from: 0,
    to: 1440,
  });
  expect(moved.start).toBe(minutesOf('22:30'));
  expect(moved.minutes).toBe(90);
});

it('lets a session that already went past midnight move but not start later than it did', () => {
  const held = spot(DAY, minutesOf('23:30'), 90);
  const target: Target = { day: '2027-01-06' };
  const shown = { from: 0, to: 1440 };
  const moved = draggedTo(held, noRoom(minutesOf('23:45'), 0, target), shown);
  expect(moved.start).toBe(minutesOf('23:30'));
  expect(moved.day).toBe('2027-01-06');
  const earlier = draggedTo(held, noRoom(minutesOf('10:00'), 0, target), {
    from: minutesOf('07:00'),
    to: minutesOf('21:00'),
  });
  expect(earlier.start).toBe(minutesOf('10:00'));
  expect(earlier.minutes).toBe(90);
});

it('keeps a pulled lower edge unchanged when it stays close to the old end', () => {
  const held = spot(DAY, minutesOf('09:00'), 60);
  expect(stretchedTo(held, minutesOf('10:04'))).toEqual(held);
  expect(stretchedTo(held, minutesOf('09:53'))).toEqual(held);
});

it('snaps a pulled lower edge to the nearest quarter, including exactly seven and a half away', () => {
  const held = spot(DAY, minutesOf('09:00'), 60);
  expect(stretchedTo(held, minutesOf('10:10'))).toEqual({ ...held, minutes: 75 });
  expect(stretchedTo(held, minutesOf('09:48'))).toEqual({ ...held, minutes: 45 });
  expect(stretchedTo(held, minutesOf('10:00') + 7.5)).toEqual({ ...held, minutes: 75 });
});

it('never makes a stretched session shorter than fifteen minutes or its own short length', () => {
  const held = spot(DAY, minutesOf('09:00'), 60);
  expect(stretchedTo(held, minutesOf('08:00'))).toEqual({ ...held, minutes: 15 });
  expect(stretchedTo(held, minutesOf('09:05'))).toEqual({ ...held, minutes: 15 });
  const shorter = spot(DAY, minutesOf('09:00'), 10);
  expect(stretchedTo(shorter, minutesOf('08:50'))).toEqual(shorter);
  expect(stretchedTo(shorter, minutesOf('09:01'))).toEqual(shorter);
});

it('will not stretch a session past midnight unless it already was', () => {
  const held = spot(DAY, minutesOf('22:00'), 60);
  expect(stretchedTo(held, minutesOf('23:59'))).toEqual({ ...held, minutes: 120 });
  expect(stretchedTo(held, 1450)).toEqual({ ...held, minutes: 120 });
  const late = spot(DAY, minutesOf('23:30'), 90);
  expect(stretchedTo(late, 1530)).toEqual(late);
  expect(stretchedTo(late, minutesOf('24:00'))).toEqual({ ...late, minutes: 30 });
});

it('pulls a span over an empty place in either direction and rounds its ends', () => {
  expect(pulledSpan(minutesOf('09:08'), minutesOf('09:38'))).toEqual({
    start: minutesOf('09:00'),
    minutes: 45,
  });
  expect(pulledSpan(minutesOf('09:38'), minutesOf('09:08'))).toEqual({
    start: minutesOf('09:00'),
    minutes: 45,
  });
});

it('keeps a pulled span at least fifteen minutes and within the day', () => {
  expect(pulledSpan(minutesOf('09:05'), minutesOf('09:06'))).toEqual({
    start: minutesOf('09:00'),
    minutes: 15,
  });
  expect(pulledSpan(0, 0)).toEqual({ start: 0, minutes: 15 });
  expect(pulledSpan(1440, 1440)).toEqual({ start: 1425, minutes: 15 });
  expect(pulledSpan(-30, 10)).toEqual({ start: 0, minutes: 15 });
  expect(pulledSpan(minutesOf('23:55'), minutesOf('23:58'))).toEqual({
    start: minutesOf('23:45'),
    minutes: 15,
  });
});

it('falls in the half hour of a press, from midnight to half past eleven at night', () => {
  expect(halfHourAt(minutesOf('09:44'))).toBe(minutesOf('09:30'));
  expect(halfHourAt(minutesOf('09:00'))).toBe(minutesOf('09:00'));
  expect(halfHourAt(minutesOf('09:29'))).toBe(minutesOf('09:00'));
  expect(halfHourAt(minutesOf('09:30'))).toBe(minutesOf('09:30'));
  expect(halfHourAt(minutesOf('23:59'))).toBe(minutesOf('23:30'));
  expect(halfHourAt(1440)).toBe(minutesOf('23:30'));
  expect(halfHourAt(-5)).toBe(0);
});

it('maps the arrows of the hours grid and of the month, with Shift where it changes the step', () => {
  expect(stepOf('ArrowUp', false, false)).toEqual({ kind: 'time', by: -1 });
  expect(stepOf('ArrowDown', false, false)).toEqual({ kind: 'time', by: 1 });
  expect(stepOf('ArrowUp', true, false)).toEqual({ kind: 'length', by: -1 });
  expect(stepOf('ArrowDown', true, false)).toEqual({ kind: 'length', by: 1 });
  expect(stepOf('ArrowLeft', false, false)).toEqual({ kind: 'across', by: -1 });
  expect(stepOf('ArrowRight', false, false)).toEqual({ kind: 'across', by: 1 });
  expect(stepOf('ArrowLeft', true, false)).toBeUndefined();
  expect(stepOf('ArrowRight', true, false)).toBeUndefined();
  expect(stepOf('ArrowLeft', false, true)).toEqual({ kind: 'across', by: -1 });
  expect(stepOf('ArrowRight', false, true)).toEqual({ kind: 'across', by: 1 });
  expect(stepOf('ArrowUp', false, true)).toEqual({ kind: 'week', by: -1 });
  expect(stepOf('ArrowDown', false, true)).toEqual({ kind: 'week', by: 1 });
  const arrows: readonly Arrow[] = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'];
  for (const arrow of arrows) {
    expect(stepOf(arrow, true, true)).toBeUndefined();
  }
});

it('steps time to the next quarter hour and keeps the length', () => {
  const one = spot(DAY, minutesOf('09:10'), 60);
  expect(stepped(one, { kind: 'time', by: 1 }, [])).toEqual({
    ...one,
    start: minutesOf('09:15'),
  });
  expect(stepped(one, { kind: 'time', by: -1 }, [])).toEqual({
    ...one,
    start: minutesOf('09:00'),
  });
  expect(stepped(spot(DAY, minutesOf('09:15'), 60), { kind: 'time', by: 1 }, []).start).toBe(
    minutesOf('09:30'),
  );
  expect(stepped(spot(DAY, minutesOf('09:15'), 60), { kind: 'time', by: -1 }, []).start).toBe(
    minutesOf('09:00'),
  );
});

it('stops time at midnight and refuses a later start that would end past it', () => {
  expect(stepped(spot(DAY, 0, 60), { kind: 'time', by: -1 }, []).start).toBe(0);
  expect(stepped(spot(DAY, 5, 30), { kind: 'time', by: -1 }, []).start).toBe(0);
  const nearEnd = spot(DAY, minutesOf('23:30'), 30);
  expect(stepped(nearEnd, { kind: 'time', by: 1 }, [])).toEqual(nearEnd);
  const justBefore = spot(DAY, minutesOf('23:15'), 30);
  expect(stepped(justBefore, { kind: 'time', by: 1 }, []).start).toBe(minutesOf('23:30'));
});

it('steps the end to the next quarter hour without going shorter than fifteen minutes', () => {
  const one = spot(DAY, minutesOf('09:10'), 40);
  expect(stepped(one, { kind: 'length', by: 1 }, [])).toEqual({ ...one, minutes: 50 });
  expect(stepped(one, { kind: 'length', by: -1 }, [])).toEqual({ ...one, minutes: 35 });
  const exact = spot(DAY, minutesOf('09:00'), 20);
  expect(stepped(exact, { kind: 'length', by: -1 }, [])).toEqual({ ...exact, minutes: 15 });
  const tooShort = spot(DAY, minutesOf('09:10'), 20);
  expect(stepped(tooShort, { kind: 'length', by: -1 }, [])).toEqual(tooShort);
});

it('will not stretch an end past midnight', () => {
  const one = spot(DAY, minutesOf('23:00'), 60);
  expect(stepped(one, { kind: 'length', by: 1 }, [])).toEqual(one);
  expect(stepped(one, { kind: 'length', by: -1 }, [])).toEqual({ ...one, minutes: 45 });
  const late = spot(DAY, minutesOf('23:30'), 60);
  expect(stepped(late, { kind: 'length', by: 1 }, [])).toEqual(late);
});

it('moves a week over month end and over the day the clock changes', () => {
  const week = (by: 1 | -1): Step => ({ kind: 'week', by });
  expect(stepped(spot('2027-01-28', 540, 60), week(1), []).day).toBe('2027-02-04');
  expect(stepped(spot('2027-02-04', 540, 60), week(-1), []).day).toBe('2027-01-28');
  expect(stepped(spot('2027-03-07', 540, 60), week(1), []).day).toBe('2027-03-14');
  expect(stepped(spot('2027-03-14', 540, 60), week(1), []).day).toBe('2027-03-21');
  expect(stepped(spot('2027-03-21', 540, 60), week(-1), []).day).toBe('2027-03-14');
});

it('moves across the day when no target names a teacher or a room', () => {
  const one = spot(DAY, minutesOf('09:00'), 60, 'ana', 'r1');
  const targets: readonly Target[] = [
    { day: '2027-01-05' },
    { day: '2027-01-06' },
    { day: '2027-01-07' },
  ];
  expect(stepped(one, { kind: 'across', by: 1 }, targets)).toEqual({
    ...one,
    day: '2027-01-06',
  });
  expect(stepped(one, { kind: 'across', by: -1 }, targets)).toEqual({
    ...one,
    day: '2027-01-04',
  });
  expect(stepped(one, { kind: 'across', by: 1 }, [])).toEqual({ ...one, day: '2027-01-06' });
});

it('moves across teachers and wraps to the next day, or to the day before', () => {
  const targets: readonly Target[] = [
    { day: DAY, who: 'ana' },
    { day: DAY, who: 'bo' },
    { day: DAY, who: 'cy' },
  ];
  const ana = spot(DAY, minutesOf('09:00'), 60, 'ana', 'r1');
  expect(stepped(ana, { kind: 'across', by: 1 }, targets)).toEqual({
    ...ana,
    who: 'bo',
  });
  const bo = { ...ana, who: 'bo' };
  expect(stepped(bo, { kind: 'across', by: -1 }, targets)).toEqual({
    ...bo,
    who: 'ana',
  });
  const cy = { ...ana, who: 'cy' };
  expect(stepped(cy, { kind: 'across', by: 1 }, targets)).toEqual({
    ...cy,
    day: '2027-01-06',
    who: 'ana',
  });
  expect(stepped(ana, { kind: 'across', by: -1 }, targets)).toEqual({
    ...ana,
    day: '2027-01-04',
    who: 'cy',
  });
});

it('moves across rooms, and changes both teacher and room when a column names both', () => {
  const rooms: readonly Target[] = [
    { day: DAY, room: 'r1' },
    { day: DAY, room: 'r2' },
  ];
  const one = spot(DAY, minutesOf('09:00'), 60, 'ana', 'r1');
  expect(stepped(one, { kind: 'across', by: 1 }, rooms)).toEqual({ ...one, room: 'r2' });
  const both: readonly Target[] = [
    { day: DAY, who: 'ana', room: 'r1' },
    { day: DAY, who: 'bo', room: 'r2' },
  ];
  expect(stepped(one, { kind: 'across', by: 1 }, both)).toEqual({
    ...one,
    who: 'bo',
    room: 'r2',
  });
});

it('goes to the first or last target on the same day when the spot stands in none of them', () => {
  const targets: readonly Target[] = [
    { day: DAY, who: 'ana' },
    { day: DAY, who: 'bo' },
    { day: DAY, who: 'cy' },
  ];
  const stranger = spot(DAY, minutesOf('09:00'), 60, 'zed', 'r1');
  expect(stepped(stranger, { kind: 'across', by: 1 }, targets)).toEqual({
    ...stranger,
    who: 'ana',
  });
  expect(stepped(stranger, { kind: 'across', by: -1 }, targets)).toEqual({
    ...stranger,
    who: 'cy',
  });
});
