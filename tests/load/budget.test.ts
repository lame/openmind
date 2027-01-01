import { describe, expect, it } from 'vitest';
import { Budget } from './budget.ts';

const stops = (why: string): never => {
  throw new Error(why);
};

describe('the most that a load test may ask', () => {
  it('lets through as many requests as were allowed, and not one more', () => {
    const budget = new Budget({ requests: 2, minutes: 1 }, () => 0, stops);
    budget.spend();
    budget.spend();
    expect(() => {
      budget.spend();
    }).toThrow('it has asked 2 times');
    expect(budget.asked).toBe(2);
  });

  it('stops when the time is over', () => {
    let now = 5_000;
    const budget = new Budget({ requests: 9, minutes: 1 }, () => now, stops);
    now += 59_999;
    budget.spend();
    now += 1;
    expect(() => {
      budget.spend();
    }).toThrow('it ran for 1 minutes');
  });

  it.each([0, -1, Number.NaN, Number.POSITIVE_INFINITY])('takes no limit of %s', (requests) => {
    expect(() => new Budget({ requests, minutes: 1 }, () => 0, stops)).toThrow('above 0');
  });
});
