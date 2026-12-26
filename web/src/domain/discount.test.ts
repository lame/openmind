import { expect, it } from 'vitest';
import { isCode, offOf } from './discount.ts';

it('reads what is off as an amount or as percent', () => {
  expect(offOf('5.50', 'USD')).toEqual({ type: 'amount', amount: 550 });
  expect(offOf('12.5%', 'USD')).toEqual({ type: 'percent', bps: 1_250 });
  expect(offOf('100%', 'USD')).toEqual({ type: 'percent', bps: 10_000 });
  for (const no of ['', '0', '0%', '%', '101%', '1.005%', 'half']) {
    expect(offOf(no, 'USD')).toBeNull();
  }
});

it('takes for a code only what is never an amount', () => {
  expect(['abc', 'SUMMER-10', '50off', 'a'.repeat(20)].every(isCode)).toBe(true);
  expect(['', 'ab', '100', '10-10', '10 off', 'verão', 'a'.repeat(21)].some(isCode)).toBe(false);
});
