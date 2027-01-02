import { expect, it } from 'vitest';
import { daysApart, shiftedDays } from './series-shift.ts';

it('counts the days between two days, forwards and backwards', () => {
  expect(daysApart('2027-01-05', '2027-01-05')).toBe(0);
  expect(daysApart('2027-01-05', '2027-01-07')).toBe(2);
  expect(daysApart('2027-01-07', '2027-01-05')).toBe(-2);
});

it('counts days over a month end and over the day the clock changes', () => {
  expect(daysApart('2027-01-31', '2027-02-02')).toBe(2);
  expect(daysApart('2027-02-28', '2027-03-01')).toBe(1);
  expect(daysApart('2027-03-13', '2027-03-15')).toBe(2);
  expect(daysApart('2027-03-14', '2027-03-15')).toBe(1);
  expect(daysApart('2027-11-06', '2027-11-08')).toBe(2);
});

it('moves places in the week around its end and keeps them in ascending order', () => {
  expect(shiftedDays([0, 2, 4], 1)).toEqual([1, 3, 5]);
  expect(shiftedDays([6, 0, 3], 1)).toEqual([0, 1, 4]);
  expect(shiftedDays([5, 6, 0], 2)).toEqual([0, 1, 2]);
  expect(shiftedDays([1, 3], -2)).toEqual([1, 6]);
  expect(shiftedDays([0], 8)).toEqual([1]);
  expect(shiftedDays([0], -8)).toEqual([6]);
  expect(shiftedDays([], 3)).toEqual([]);
});
