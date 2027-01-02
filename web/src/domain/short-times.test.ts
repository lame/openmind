import { expect, it } from 'vitest';
import { clockShort, daysText, shortDayText, spanText } from './short-times.ts';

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
