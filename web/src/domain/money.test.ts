import { expect, it } from 'vitest';
import { cents } from './cents.ts';
import { amountOf, amountText, moneyText } from './money.ts';

it('writes an amount in the smallest unit of its currency', () => {
  expect(moneyText(cents(15_050), 'USD', 'en')).toBe('$150.50');
  expect(moneyText(cents(-5), 'USD', 'en')).toBe('-$0.05');
  expect(moneyText(cents(15_050), 'JPY', 'en')).toBe('¥15,050');
  // `Intl` alone would leave the hundredths out, and the server counts them.
  expect(moneyText(cents(1_500_050), 'COP', 'en')).toBe('COP\u00a015,000.50');
  expect(amountOf('15000', 'COP')).toBe(1_500_000);
  expect(moneyText(cents(15_050), null, 'en')).toBe('15050');
});

it('writes the largest amount to the cent', () => {
  const most = cents(Number.MAX_SAFE_INTEGER);
  expect(moneyText(most, 'USD', 'en')).toBe('$90,071,992,547,409.91');
  expect(amountText(most, 'USD')).toBe('90071992547409.91');
});

it('reads what was typed, and refuses a part of a cent', () => {
  expect(['150', '150.5', '1,15', '0.07'].map((one) => amountOf(one, 'USD'))).toEqual([
    15_000, 15_050, 115, 7,
  ]);
  for (const no of ['', '1.005', '-5', '1e3', '$5']) {
    expect(amountOf(no, 'USD')).toBeNull();
  }
});
