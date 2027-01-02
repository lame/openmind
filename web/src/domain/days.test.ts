import { expect, it } from 'vitest';
import {
  clockShort,
  dateText,
  dayIn,
  daysText,
  isDay,
  later,
  momentOn,
  onClock,
  shortDayText,
  spanText,
  timeText,
  weekOf,
} from './days.ts';

it("knows the studio's day, not the one of UTC", () => {
  const late = new Date('2027-01-06T03:00:00Z');
  expect(dayIn('America/New_York', late)).toBe('2027-01-05');
  expect(dayIn('Europe/Madrid', late)).toBe('2027-01-06');
});

it('counts days across months and clock changes', () => {
  expect(later('2027-02-28', 1)).toBe('2027-03-01');
  expect(later('2027-03-13', 2)).toBe('2027-03-15');
});

it('begins a week on Monday', () => {
  expect(weekOf('2027-01-10')).toEqual(weekOf('2027-01-04'));
  expect(weekOf('2027-01-10')[0]).toBe('2027-01-04');
  expect(weekOf('2027-01-10')[6]).toBe('2027-01-10');
});

it('reads days and times', () => {
  const days = ['2027-01-05', '2027-13-05', '2027-02-30', 'tomorrow', '2027-01'];
  expect(days.filter(isDay)).toEqual(['2027-01-05']);
  expect(timeText('18:30', 'en')).toMatch(/6:30\sPM/);
  expect(timeText('18:30', 'es')).toBe('18:30');
});

it('writes a far day with its year, and leaves what is no day', () => {
  expect(dateText('1990-06-30', 'en')).toBe('June 30, 1990');
  expect(dateText('soon', 'en')).toBe('soon');
});

it('writes a short day and a range of days', () => {
  expect(shortDayText('2027-01-05', 'en')).toBe('Tue, Jan 5');
  expect(daysText('2027-01-04', '2027-01-10', 'en')).toMatch(/^Jan 4\s–\s10$/);
  expect(daysText('2027-01-25', '2027-01-31', 'en')).toMatch(/^Jan 25\s–\s31$/);
});

it('writes a span of time, also when it goes past midnight', () => {
  expect(spanText('18:30', 60, 'en')).toMatch(/^6:30\s–\s7:30\sPM$/);
  expect(spanText('18:30', 60, 'es')).toBe('18:30–19:30');
  expect(spanText('23:30', 60, 'en')).toMatch(/^11:30\sPM\s–\s12:30\sAM$/);
});

it('writes the clock as short as fits in a small box', () => {
  expect(clockShort('09:30', 'en')).toBe('9:30');
  expect(clockShort('09:00', 'en')).toBe('9');
  expect(clockShort('09:30', 'es')).toBe('9:30');
  expect(clockShort('09:00', 'es')).toBe('9:00');
});

it('turns a day and time of a place into a moment, and back', () => {
  const zone = 'America/New_York';
  const winter = { day: '2027-01-07', time: '10:00' };
  expect(momentOn(zone, winter)).toBe('2027-01-07T15:00:00.000Z');
  expect(onClock(zone, '2027-01-07T15:00:00Z')).toEqual(winter);
  expect(momentOn(zone, { day: '2027-07-01', time: '23:30' })).toBe('2027-07-02T03:30:00.000Z');
  // Just after the clock went on, and just before.
  expect(momentOn(zone, { day: '2027-03-14', time: '03:00' })).toBe('2027-03-14T07:00:00.000Z');
  expect(momentOn(zone, { day: '2027-03-14', time: '01:30' })).toBe('2027-03-14T06:30:00.000Z');
  // The clock never showed 2:30 that day.
  const skipped = momentOn(zone, { day: '2027-03-14', time: '02:30' });
  expect(onClock(zone, skipped).time).toBe('03:30');
  const east = momentOn('Europe/Paris', { day: '2027-03-28', time: '02:30' });
  expect(onClock('Europe/Paris', east).time).toBe('03:30');
});
