import { expect, it } from 'vitest';
import { daysOf, readReportsPlace } from './place.ts';

const TODAY = '2027-03-10';

it.each([
  [undefined, '2027-02-09', '2027-03-10'],
  ['90', '2026-12-11', '2027-03-10'],
  ['365', '2026-03-11', '2027-03-10'],
  ['month', '2027-03-01', '2027-03-10'],
  ['last-month', '2027-02-01', '2027-02-28'],
] as const)('knows the days of %s', (period, from, until) => {
  expect(daysOf({ period }, TODAY)).toEqual({ from, until });
});

it('takes days of one’s own, and the usual ones where they are missing', () => {
  expect(daysOf({ period: 'own', from: '2027-01-01', until: '2027-01-31' }, TODAY)).toEqual({
    from: '2027-01-01',
    until: '2027-01-31',
  });
  expect(daysOf({ period: 'own' }, TODAY)).toEqual(daysOf({}, TODAY));
});

it('reads an address, and leaves out what it does not know', () => {
  expect(readReportsPlace({ period: 90, view: 'stay', who: 'visits', studio: 'stu_1' })).toEqual({
    period: '90',
    view: 'stay',
    who: 'visits',
    studio: 'stu_1',
  });
  expect(readReportsPlace({ period: 'ever', view: 'x', who: 'all', from: 'today' })).toEqual({});
});
