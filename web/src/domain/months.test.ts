import { expect, it } from 'vitest';
import { isMonth, lastDay, monthAfter, monthText, weeksOfMonth } from './months.ts';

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

it('covers the weeks that a month touches, from Monday to Sunday', () => {
  const february = weeksOfMonth('2027-02');
  expect(february).toHaveLength(28);
  expect(february[0]).toBe('2027-02-01');
  expect(february[27]).toBe('2027-02-28');
  const january = weeksOfMonth('2027-01');
  expect(january).toHaveLength(35);
  expect(january[0]).toBe('2026-12-28');
  expect(january[34]).toBe('2027-01-31');
  const may = weeksOfMonth('2027-05');
  expect(may).toHaveLength(42);
  expect(may[0]).toBe('2027-04-26');
  expect(may[41]).toBe('2027-06-06');
});
