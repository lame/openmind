import { expect, it } from 'vitest';
import { decimalOf, wholeOf } from './exact.ts';

it('reads a decimal digit by digit', () => {
  expect(['1.15', '1,15', '1.1', '1', ' 0.07 '].map((one) => wholeOf(one, 2, 9))).toEqual([
    115, 115, 110, 100, 7,
  ]);
  for (const no of ['', '1.155', '1.', '.5', '-1', '1e3', '1.2.3', 'ten', '1234567890']) {
    expect(wholeOf(no, 2, 9)).toBeNull();
  }
});

it('writes it the same way', () => {
  expect(decimalOf(1_999, 2)).toBe('19.99');
  expect(decimalOf(-5, 2)).toBe('-0.05');
  expect(decimalOf(0, 2)).toBe('0.00');
  expect(decimalOf(1_500, 0)).toBe('1500');
  // As a fraction, this one ends in 90.
  expect(decimalOf(Number.MAX_SAFE_INTEGER, 2)).toBe('90071992547409.91');
  expect(() => decimalOf(0.5, 2)).toThrow(RangeError);
});

it('gives back every amount', () => {
  for (let amount = 0; amount <= 20_000; amount += 1) {
    expect(wholeOf(decimalOf(amount, 2), 2, 9)).toBe(amount);
  }
});
