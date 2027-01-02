import { expect, it } from 'vitest';
import { clashOf, firstFree, usualIfFree, usualOf, type Taken } from './clashes.ts';
import { minutesOf } from './day-grid.ts';
import type { Spot } from './moving.ts';

const DAY = '2027-01-05';
const MORNING = { day: DAY, time: '08:00' };

const spot = (
  day: string,
  start: number,
  minutes: number,
  ...whoRoom: [who?: string | null, room?: string | null]
): Spot => {
  const [who = null, room = null] = whoRoom;
  return { day, start, minutes, who, room };
};

const taken = (
  id: string,
  day: string,
  start: number,
  ...rest: [minutes: number, who?: string | null, room?: string | null]
): Taken => {
  const [minutes, who = null, room = null] = rest;
  return { id, day, start, minutes, who, room };
};

it('calls a start before now past, unless it is the same start as it was', () => {
  const now = { day: DAY, time: '10:00' };
  const before = spot(DAY, minutesOf('09:00'), 60);
  expect(clashOf(before, [], { now })).toEqual({ kind: 'past' });
  const ongoing = { ...before, minutes: 120 };
  expect(clashOf(ongoing, [], { now, was: before })).toBeUndefined();
  expect(clashOf(before, [], { now, was: before })).toEqual({ kind: 'past' });
  const movedEarlier = { ...before, start: minutesOf('08:00'), minutes: 240 };
  expect(clashOf(movedEarlier, [], { now, was: before })).toEqual({ kind: 'past' });
});

it('does not call a start at now or on a later day past', () => {
  const now = { day: DAY, time: '10:00' };
  expect(clashOf(spot(DAY, minutesOf('10:00'), 60), [], { now })).toBeUndefined();
  expect(clashOf(spot('2027-01-06', minutesOf('08:00'), 60), [], { now })).toBeUndefined();
});

it('finds the earliest teacher clash and puts the teacher before the room', () => {
  const target = spot(DAY, minutesOf('10:00'), 30, 'ana', 'r1');
  const laterTeacher = taken('t2', DAY, minutesOf('10:05'), 30, 'ana', 'r2');
  const earlierTeacher = taken('t1', DAY, minutesOf('09:30'), 60, 'ana', 'r2');
  const thirdTeacher = taken('t3', DAY, minutesOf('09:45'), 30, 'ana', 'r3');
  const room = taken('room', DAY, minutesOf('09:00'), 120, 'bo', 'r1');
  expect(clashOf(target, [laterTeacher, thirdTeacher, earlierTeacher], { now: MORNING })).toEqual({
    kind: 'teacher',
    with: 't1',
  });
  expect(clashOf(target, [room, laterTeacher], { now: MORNING })).toEqual({
    kind: 'teacher',
    with: 't2',
  });
});

it('reports a room clash when the teacher is free', () => {
  const target = spot(DAY, minutesOf('10:00'), 30, 'ana', 'r1');
  const room = taken('room', DAY, minutesOf('10:00'), 30, 'bo', 'r1');
  expect(clashOf(target, [room], { now: MORNING })).toEqual({ kind: 'room', with: 'room' });
});

it('keeps sessions that only touch out of each other', () => {
  const before = taken('before', DAY, minutesOf('09:00'), 60, 'ana', 'r1');
  expect(
    clashOf(spot(DAY, minutesOf('10:00'), 60, 'ana', 'r1'), [before], { now: MORNING }),
  ).toBeUndefined();
  expect(
    clashOf(spot(DAY, minutesOf('08:00'), 60, 'ana', 'r1'), [before], { now: MORNING }),
  ).toBeUndefined();
});

it('sees a session that goes past midnight on the next day', () => {
  const now = { day: DAY, time: '20:00' };
  const late = spot(DAY, minutesOf('23:00'), 120, 'ana', 'r1');
  const early = taken('early', '2027-01-06', minutesOf('00:30'), 30, 'ana', 'r2');
  expect(clashOf(late, [early], { now })).toEqual({ kind: 'teacher', with: 'early' });
});

it('leaves out the session with the same id', () => {
  const target = spot(DAY, minutesOf('10:00'), 60, 'ana', 'r1');
  const own = taken('own', DAY, minutesOf('10:00'), 60, 'ana', 'r1');
  expect(clashOf(target, [own], { now: MORNING, id: 'own' })).toBeUndefined();
  expect(clashOf(target, [own], { now: MORNING })).toEqual({ kind: 'teacher', with: 'own' });
});

it('does not clash by a teacher or a room that is null', () => {
  const target = spot(DAY, minutesOf('10:00'), 60);
  const other = taken('other', DAY, minutesOf('10:00'), 60);
  expect(clashOf(target, [other], { now: MORNING })).toBeUndefined();
});

it('still reports a clash that already happened at the old spot', () => {
  const was = spot(DAY, minutesOf('10:00'), 60, 'ana', 'r1');
  const other = taken('other', DAY, minutesOf('10:00'), 60, 'ana', 'r2');
  const moved = spot(DAY, minutesOf('10:15'), 60, 'ana', 'r1');
  expect(clashOf(moved, [other], { now: MORNING, was })).toEqual({
    kind: 'teacher',
    with: 'other',
  });
});

it('takes the first free quarter hour from the start on', () => {
  const wanted = spot(DAY, minutesOf('09:10'), 60, 'ana', 'r1');
  const blocked = taken('blocked', DAY, minutesOf('09:15'), 15, 'ana', 'r2');
  const now = { day: DAY, time: '08:00' };
  expect(firstFree(wanted, [blocked], now)).toEqual({ ...wanted, start: minutesOf('09:30') });
  expect(firstFree(spot(DAY, minutesOf('23:00'), 60), [], now).start).toBe(minutesOf('23:00'));
});

it('starts at now when the spot is before it', () => {
  const now = { day: DAY, time: '09:00' };
  const wanted = spot(DAY, minutesOf('08:10'), 60);
  expect(firstFree(wanted, [], now).start).toBe(minutesOf('09:00'));
});

it('goes to the next day at its own start when no quarter that day ends by midnight', () => {
  const now = { day: DAY, time: '08:00' };
  const wanted = spot(DAY, minutesOf('23:10'), 60, 'ana', 'r1');
  expect(firstFree(wanted, [], now)).toEqual({ ...wanted, day: '2027-01-06' });
});

it('names the most used teacher and room, keeping the first on a tie and ignoring null', () => {
  expect(
    usualOf([
      { who: 'ana', room: 'r1' },
      { who: 'bo', room: 'r2' },
      { who: 'ana', room: 'r2' },
    ]),
  ).toEqual({ who: 'ana', room: 'r2' });
  expect(
    usualOf([
      { who: 'ana', room: 'r1' },
      { who: 'bo', room: 'r2' },
    ]),
  ).toEqual({ who: 'ana', room: 'r1' });
  expect(
    usualOf([
      { who: null, room: null },
      { who: 'ana', room: 'r1' },
      { who: null, room: null },
      { who: 'ana', room: 'r1' },
    ]),
  ).toEqual({ who: 'ana', room: 'r1' });
  expect(usualOf([])).toEqual({ who: null, room: null });
  expect(
    usualOf([
      { who: null, room: null },
      { who: null, room: null },
    ]),
  ).toEqual({ who: null, room: null });
});

it('fills both teacher and room from the usual ones when the spot has neither', () => {
  const wanted = spot(DAY, minutesOf('10:00'), 60);
  expect(usualIfFree(wanted, { who: 'ana', room: 'r1' }, [])).toEqual({
    ...wanted,
    who: 'ana',
    room: 'r1',
  });
});

it('keeps a teacher or room that the spot already has', () => {
  const wanted = spot(DAY, minutesOf('10:00'), 60, 'bo', null);
  expect(usualIfFree(wanted, { who: 'ana', room: 'r1' }, [])).toEqual({
    ...wanted,
    room: 'r1',
  });
});

it('leaves the teacher out when the usual teacher clashes but still fills the room', () => {
  const wanted = spot(DAY, minutesOf('10:00'), 60);
  const other = taken('other', DAY, minutesOf('10:00'), 60, 'ana', 'r2');
  expect(usualIfFree(wanted, { who: 'ana', room: 'r1' }, [other])).toEqual({
    ...wanted,
    who: null,
    room: 'r1',
  });
});

it('leaves the room out when the usual room clashes but still fills the teacher', () => {
  const wanted = spot(DAY, minutesOf('10:00'), 60);
  const other = taken('other', DAY, minutesOf('10:00'), 60, 'bo', 'r1');
  expect(usualIfFree(wanted, { who: 'ana', room: 'r1' }, [other])).toEqual({
    ...wanted,
    who: 'ana',
    room: null,
  });
});

it('fills one side even when the other side that was already there clashes', () => {
  const teacherClashes = spot(DAY, minutesOf('10:00'), 60, 'bo', null);
  const forTeacher = taken('other', DAY, minutesOf('10:00'), 60, 'bo', 'r2');
  expect(usualIfFree(teacherClashes, { who: 'ana', room: 'r1' }, [forTeacher])).toEqual({
    ...teacherClashes,
    room: 'r1',
  });
  const roomClashes = spot(DAY, minutesOf('10:00'), 60, null, 'r2');
  const forRoom = taken('other2', DAY, minutesOf('10:00'), 60, 'bo', 'r2');
  expect(usualIfFree(roomClashes, { who: 'ana', room: 'r1' }, [forRoom])).toEqual({
    ...roomClashes,
    who: 'ana',
  });
});

it('leaves null usual fields alone and changes nothing when both choices clash', () => {
  const wanted = spot(DAY, minutesOf('10:00'), 60);
  expect(usualIfFree(wanted, { who: null, room: 'r1' }, [])).toEqual({
    ...wanted,
    room: 'r1',
  });
  const other = taken('other', DAY, minutesOf('10:00'), 60, 'ana', 'r1');
  expect(usualIfFree(wanted, { who: 'ana', room: 'r1' }, [other])).toEqual(wanted);
});
