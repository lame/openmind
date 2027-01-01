import { expect, it } from 'vitest';
import { cents } from './cents.ts';
import { amountsOf, giftAmount, type GiftAmounts } from './gift.ts';

const terms: GiftAmounts = {
  choices: [cents(5_000), cents(50_000)],
  custom: { least: cents(1_000), most: cents(20_000) },
};

it('takes the amounts on offer and no others', () => {
  const typed = ['50', '500', '10', '200,00', '9.99', '200.01', '0', '', 'fifty'];
  expect(typed.map((one) => giftAmount(one, terms, 'USD'))).toEqual([
    5_000,
    50_000,
    1_000,
    20_000,
    null,
    null,
    null,
    null,
    null,
  ]);
  const fixed = { ...terms, custom: null };
  expect(giftAmount('10', fixed, 'USD')).toBeNull();
});

it('reads several amounts', () => {
  expect(amountsOf(' 25 50,50  100 25', 'USD')).toEqual([2_500, 5_050, 10_000]);
  expect(amountsOf('', 'USD')).toEqual([]);
  expect(amountsOf('25 x', 'USD')).toBeNull();
  expect(amountsOf('25 0', 'USD')).toBeNull();
});
