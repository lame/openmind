import { amountOf } from './money.ts';
import { millionthsOf } from './percent.ts';

export type Off =
  | { readonly type: 'percent'; readonly bps: number }
  | { readonly type: 'amount'; readonly amount: number };

/** "10%" or "5.00". `null` for what is neither. */
export function offOf(text: string, currency: string): Off | null {
  if (!text.endsWith('%')) {
    const amount = amountOf(text, currency);
    return amount === null || amount === 0 ? null : { type: 'amount', amount };
  }
  const bps = (millionthsOf(text.slice(0, -1)) ?? 0) / 100;
  return bps > 0 && Number.isInteger(bps) ? { type: 'percent', bps } : null;
}

/** Whether it can be a code. One has a letter, so it is never an amount. */
export const isCode = (text: string): boolean =>
  /^[a-z0-9-]{3,20}$/i.test(text) && /[a-z]/i.test(text);
