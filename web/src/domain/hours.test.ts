import { expect, it } from 'vitest';
import { hoursText, hoursTyped, minutesOf } from './hours.ts';

it('reads hours with a point or a comma', () => {
  expect(['1', '1.5', '0,25', '200', '1.75'].map(minutesOf)).toEqual([60, 90, 15, 12_000, 105]);
});

it('takes nothing that is no time', () => {
  expect(['', '0', '-1', '1:30', 'two', '1.755'].map(minutesOf)).toEqual(
    Array.from({ length: 6 }, () => null),
  );
});

it('gives back what was typed', () => {
  expect([15, 20, 90, 12_000].map((minutes) => minutesOf(hoursTyped(minutes)))).toEqual([
    15, 20, 90, 12_000,
  ]);
  expect(hoursTyped(null)).toBe('');
});

it('writes hours in the way of the language', () => {
  expect(hoursText(105, 'en')).toBe('1.75');
  expect(hoursText(105, 'es')).toBe('1,75');
  expect(hoursText(60, 'en')).toBe('1');
});
