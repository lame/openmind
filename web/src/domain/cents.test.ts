import { expect, expectTypeOf, it } from 'vitest';
import {
  type Cents,
  cents,
  isCents,
  minus,
  negated,
  plainOf,
  sizeOf,
  smaller,
  sumOf,
  times,
  ZERO,
} from './cents.ts';

it('takes whole cents and nothing else', () => {
  for (const good of [0, 1, -1_999, Number.MAX_SAFE_INTEGER]) {
    expect(cents(good)).toBe(good);
  }
  for (const bad of [0.5, 19.99, Number.NaN, Infinity, Number.MAX_SAFE_INTEGER + 1]) {
    expect(isCents(bad)).toBe(false);
    expect(() => cents(bad)).toThrow(RangeError);
  }
});

it('calculates to the cent', () => {
  const [ten, three] = [cents(1_010), cents(303)];
  expect(sumOf([ten, three, negated(ten)])).toBe(303);
  expect(sumOf([])).toBe(0);
  expect(minus(three, ten)).toBe(-707);
  expect(sizeOf(minus(three, ten))).toBe(707);
  expect(times(three, 3)).toBe(909);
  expect(smaller(ten, three)).toBe(303);
  // A zero below zero would be written as "-0".
  expect(Object.is(negated(ZERO), 0)).toBe(true);
});

it('refuses a sum that is not exact any more', () => {
  const most = cents(Number.MAX_SAFE_INTEGER);
  expect(() => sumOf([most, cents(1)])).toThrow(RangeError);
  expect(() => times(most, 2)).toThrow(RangeError);
  expect(() => times(cents(5), 0.5)).toThrow(RangeError);
});

it('has no other number for an amount', () => {
  const count = plainOf(cents(5));
  expectTypeOf(cents(5)).toExtend<Cents>();
  expectTypeOf(count).not.toExtend<Cents>();
});
