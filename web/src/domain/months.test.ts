import { expect, it } from 'vitest';
import { isMonth, lastDay, monthAfter, monthText } from './months.ts';

it('goes from month to month over the end of a year', () => {
  expect(monthAfter('2026-12', 1)).toBe('2027-01');
  expect(monthAfter('2027-01', -1)).toBe('2026-12');
  expect(monthAfter('2027-02', 1)).toBe('2027-03');
});

it('knows the last day of a month', () => {
  expect(['2027-01', '2027-02', '2028-02', '2027-04'].map(lastDay)).toEqual([
    '2027-01-31',
    '2027-02-28',
    '2028-02-29',
    '2027-04-30',
  ]);
});

it('reads and says a month', () => {
  expect(['2027-01', '2027-13', '2027-1', ''].map(isMonth)).toEqual([true, false, false, false]);
  expect(monthText('2027-01', 'en')).toBe('January 2027');
});
