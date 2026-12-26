import { amountOf } from './money.ts';

/** What a gift card can be worth. */
export interface GiftAmounts {
  readonly choices: readonly number[];
  /** Any amount between these two. */
  readonly custom?: { readonly least: number; readonly most: number } | null;
}

/** What someone typed, if the gift card can be had with that amount. */
export function giftAmount(text: string, terms: GiftAmounts, currency: string): number | null {
  const amount = amountOf(text, currency);
  if (amount === null || amount === 0) {
    return null;
  }
  const { choices, custom } = terms;
  const isWithin = custom != null && custom.least <= amount && amount <= custom.most;
  return isWithin || choices.includes(amount) ? amount : null;
}

/** Such as "25 50 100", in the smallest unit. `null` if one of them is no amount. */
export function amountsOf(text: string, currency: string): number[] | null {
  const all = text.split(/[\s;]+/).filter((one) => one !== '');
  const amounts = all.flatMap((one) => amountOf(one, currency) ?? []);
  return amounts.length === all.length && !amounts.includes(0) ? [...new Set(amounts)] : null;
}
