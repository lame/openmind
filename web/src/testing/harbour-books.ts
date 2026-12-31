import type { Schemas } from '../api/client.ts';
import { cents, ZERO } from '../domain/cents.ts';

/** The books of a made-up studio in January. */
const line = (
  account: string,
  group: Schemas['StatementLine']['group'],
  amount: number,
  other_merchant_id: string | null = null,
): Schemas['StatementLine'] => ({ account, group, amount: cents(amount), other_merchant_id });
export const january: Schemas['MoneyStatement'] = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour',
  currency: 'USD',
  income: cents(50_000),
  costs: cents(1_500),
  result: cents(48_500),
  earned: [line('revenue_classes', 'income', 50_000), line('processing_fees', 'cost', 1_500)],
  standing: [
    line('provider_clearing', 'has', 20_000),
    line('due_between_studios', 'has', 700, 'mer_2'),
    line('deferred_revenue', 'owes', 9_000),
  ],
  closed_through: '2026-11-30',
  check: { at: '2027-01-05T09:00:00Z', off: [] },
  merchants: [{ merchant_id: 'mer_1', name: 'Harbour' }],
};
const alone = (amount: number): Schemas['Compared'] => ({
  amount: cents(amount),
  before: ZERO,
  year_before: ZERO,
});
export const januaryReport: Schemas['MonthReport'] = {
  merchant_id: 'mer_1',
  currency: 'USD',
  from: '2027-01-01',
  until: '2027-01-31',
  state: 'not_over',
  today: '2027-01-05',
  studios: [{ studio_id: 'stu_1', name: 'Bay' }],
  has_before: false,
  has_year_before: false,
  lines: [
    { account: 'revenue_classes', group: 'income', expense: null, amounts: alone(50_000) },
    { account: 'processing_fees', group: 'cost', expense: null, amounts: alone(1_500) },
  ],
  income: alone(50_000),
  costs: alone(1_500),
  result: alone(48_500),
  tax: alone(0),
  to_do: [],
};
