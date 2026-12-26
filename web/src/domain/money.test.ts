import { expect, it } from 'vitest';
import { moneyText } from './money.ts';

it('writes an amount in the smallest unit of its currency', () => {
  expect(moneyText(15_050, 'USD', 'en')).toBe('$150.50');
  expect(moneyText(-5, 'USD', 'en')).toBe('-$0.05');
  expect(moneyText(15_050, 'JPY', 'en')).toBe('¥15,050');
  expect(moneyText(15_050, null, 'en')).toBe('15050');
});
