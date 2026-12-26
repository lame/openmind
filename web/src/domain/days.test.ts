import { expect, it } from 'vitest';
import { dateText, dayIn, isDay, later, timeText, weekOf } from './days.ts';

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
  expect([isDay('2027-01-05'), isDay('2027-13-05'), isDay('tomorrow')]).toEqual([
    true,
    false,
    false,
  ]);
  expect(timeText('18:30', 'en')).toMatch(/6:30\sPM/);
  expect(timeText('18:30', 'es')).toBe('18:30');
});

it('writes a far day with its year, and leaves what is no day', () => {
  expect(dateText('1990-06-30', 'en')).toBe('June 30, 1990');
  expect(dateText('soon', 'en')).toBe('soon');
});
