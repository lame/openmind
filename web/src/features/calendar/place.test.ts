import { expect, it } from 'vitest';
import { readCalendarPlace, teachersOf, withTeacher, type CalendarPlace } from './place.ts';
import { dayBeside, shownDays } from './shown-days.ts';

it('reads the calendar place and leaves out what is missing or not known', () => {
  expect(
    readCalendarPlace({
      view: 'month',
      by: 'room',
      teacher: 'per_1,per_2',
      room: 'rom_1',
      session: 'ses_1',
      hours: 'per_2',
    }),
  ).toEqual({
    view: 'month',
    by: 'room',
    teacher: 'per_1,per_2',
    room: 'rom_1',
    session: 'ses_1',
    hours: 'per_2',
  });
  expect(readCalendarPlace({})).toEqual({});
  expect(
    readCalendarPlace({
      view: 'year',
      by: 'day',
      teacher: 2,
      room: '',
      session: ['ses_1'],
      hours: '',
    }),
  ).toEqual({});
  expect(readCalendarPlace({ view: null, by: {}, teacher: null, room: null, hours: null })).toEqual(
    {},
  );
});

it('parts the teachers at commas and ignores empty ones', () => {
  expect(teachersOf({})).toEqual([]);
  expect(teachersOf({ teacher: '' })).toEqual([]);
  expect(teachersOf({ teacher: ' per_1, per_2 ,, ' })).toEqual(['per_1', 'per_2']);
});

it('adds and takes away a teacher, and leaves teacher undefined when none is left', () => {
  const start: CalendarPlace = { studio: 'stu_1', view: 'week' };
  const one = withTeacher(start, 'per_1');
  expect(one).toEqual({ studio: 'stu_1', view: 'week', teacher: 'per_1' });
  const two = withTeacher(one, 'per_2');
  expect(two).toEqual({ studio: 'stu_1', view: 'week', teacher: 'per_1,per_2' });
  const back = withTeacher(two, 'per_1');
  expect(back).toEqual({ studio: 'stu_1', view: 'week', teacher: 'per_2' });
  const none = withTeacher(back, 'per_2');
  expect(none).toStrictEqual({ studio: 'stu_1', view: 'week', teacher: undefined });
});

it('shows the day, week, month or list around a day', () => {
  expect(shownDays('day', '2027-01-06', false)).toEqual(['2027-01-06']);
  expect(shownDays('week', '2027-01-06', false)).toEqual([
    '2027-01-04',
    '2027-01-05',
    '2027-01-06',
    '2027-01-07',
    '2027-01-08',
    '2027-01-09',
    '2027-01-10',
  ]);
  expect(shownDays('week', '2027-01-06', true)).toEqual(['2027-01-06', '2027-01-07', '2027-01-08']);
  expect(shownDays('list', '2027-01-28', false)).toEqual([
    '2027-01-28',
    '2027-01-29',
    '2027-01-30',
    '2027-01-31',
    '2027-02-01',
    '2027-02-02',
    '2027-02-03',
  ]);
  const month = shownDays('month', '2027-01-15', false);
  expect(month).toHaveLength(35);
  expect(month[0]).toBe('2026-12-28');
  expect(month[34]).toBe('2027-01-31');
});

it('steps beside by a day, a week, three days when narrow, a list or a month', () => {
  expect(dayBeside('day', '2027-01-06', 1, false)).toBe('2027-01-07');
  expect(dayBeside('day', '2027-01-06', -1, false)).toBe('2027-01-05');
  expect(dayBeside('week', '2027-01-06', 1, false)).toBe('2027-01-13');
  expect(dayBeside('week', '2027-01-06', -1, true)).toBe('2027-01-03');
  expect(dayBeside('list', '2027-01-06', 1, false)).toBe('2027-01-13');
  expect(dayBeside('month', '2027-01-20', 1, false)).toBe('2027-02-01');
  expect(dayBeside('month', '2027-01-20', -1, false)).toBe('2026-12-01');
});
