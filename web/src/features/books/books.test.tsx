// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const keeper: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'money.view' }, { permission: 'money.edit' }],
};
const line = (
  account: string,
  group: Schemas['StatementLine']['group'],
  amount: number,
  other_merchant_id: string | null = null,
): Schemas['StatementLine'] => ({ account, group, amount, other_merchant_id });
const january: Schemas['MoneyStatement'] = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour',
  currency: 'USD',
  income: 50_000,
  costs: 1_500,
  result: 48_500,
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
const odd = (
  reference: string,
  kind: Schemas['OddMove']['kind'],
  amount: number,
  order_id: string | null = null,
): Schemas['OddMove'] => ({
  reference,
  kind,
  amount,
  order_id,
  at: '2027-01-03T14:00:00Z',
  currency: 'USD',
});
const atStripe: Schemas['Payouts'] = {
  merchant_id: 'mer_1',
  currency: 'USD',
  read_until: '2027-01-05T13:00:00Z',
  is_behind: false,
  waiting: 20_000,
  waiting_elsewhere: 0,
  items: [
    {
      payout_id: 'pyt_3',
      amount: 3_000,
      elsewhere: 500,
      arrives_on: '2027-01-07',
      state: 'on_the_way',
    },
    { payout_id: 'pyt_2', amount: 2_000, elsewhere: 0, arrives_on: '2027-01-02', state: 'failed' },
    { payout_id: 'pyt_1', amount: 1_000, elsewhere: 0, arrives_on: '2027-01-01', state: 'arrived' },
  ],
  to_look_at: [],
};
const STATEMENT = '/api/v1/money/statement';
const PAYOUTS = '/api/v1/money/payouts';
const CLOSE = '/api/v1/money/close-month';
const CASH = '/api/v1/money/cash';
const COUNT = '/api/v1/money/cash/count';
const office = { '/api/v1/me': keeper, [STATEMENT]: january, [PAYOUTS]: atStripe };
const rows = async () => (await screen.findAllByRole('row')).map((row) => row.textContent);
const items = async () => (await screen.findAllByRole('listitem')).map((one) => one.textContent);

it('says whether the books added up when they were counted a second time', async () => {
  open('/books', office);
  await screen.findByText(/All is well/);
  cleanup();
  const off: Schemas['Mismatch'][] = [
    { part: 'client_credit', over: 300 },
    { part: 'receivable', over: 200 },
    { part: 'entries', over: 100 },
  ];
  const at = '2027-01-05T09:00:00Z';
  open('/books', { ...office, [STATEMENT]: { ...january, check: { at, off } } });
  await screen.findByRole('heading', { name: 'The books do not add up' });
  expect(await items()).toEqual(
    expect.arrayContaining([
      'Credit of clients: $3.00 too little',
      'Sold and not paid yet: $2.00 too much',
      'Entries whose two sides differ: $1.00 too much',
    ]),
  );
});

it('shows what a month brought, and what the studio has and owes', async () => {
  open('/books', office);
  await screen.findByRole('heading', { name: 'January 2027' });
  expect(await rows()).toEqual([
    'WhatHow much',
    'Classes and sessions$500.00',
    'Income$500.00',
    'Fees of Stripe$15.00',
    'Costs$15.00',
    'Income less costs$485.00',
    'WhatHow much',
    'At Stripe$200.00',
    'Between studios$7.00',
    'WhatHow much',
    'Paid and not used yet$90.00',
  ]);
  // The month is not over yet.
  expect(screen.queryByRole('button', { name: 'Close this month' })).toBeNull();
  expect(screen.queryByLabelText('Whose books')).toBeNull();
});

it('says what Stripe sent to the bank', async () => {
  open('/books', office);
  expect(await items()).toEqual([
    '$30.00 · there on January 7, 2027$5.00 of it was not paid here, so the books do not have it.',
    '$20.00 · the bank sent it back',
    '$10.00 · there since January 1, 2027',
  ]);
  expect(screen.queryByText('Have a look at Stripe')).toBeNull();
});

it('names what a person has to look at', async () => {
  open('/books', {
    ...office,
    [PAYOUTS]: {
      ...atStripe,
      is_behind: true,
      waiting_elsewhere: 900,
      items: [],
      to_look_at: [
        odd('txn_4', 'dispute', -2_000, 'ord_1'),
        odd('txn_3', 'dispute', 2_000),
        odd('txn_2', 'paid_back_there', -1_000),
        odd('txn_1', 'unknown', 5),
        odd('txn_0', 'paid_back_there', 1_000),
      ],
    },
  });
  const said = (await items()).map((one) => one.replace(/^.*txn_/, ''));
  expect(said).toEqual([
    '4A client’s bank took a payment back. Answer it at Stripe in time.See the sale',
    '3A payment that a bank had taken back is yours again.',
    '2Paid back at Stripe itself. The client still has what they bought, and it counts as a cost.',
    '1We do not know what this is, so the books do not have it.',
    '0Money that was paid back at Stripe itself did not arrive, and is yours again.',
  ]);
  expect(screen.getByText(/^We could not read any further/)).toBeTruthy();
  expect(screen.getByRole('link', { name: 'See the sale' }).getAttribute('href')).toBe(
    '/sales/ord_1',
  );
  expect(
    screen.getByText('$9.00 of it was not paid here, so the books do not have it.'),
  ).toBeTruthy();
  expect(screen.getByText('Nothing yet.')).toBeTruthy();
});

it('closes a month that is over', async () => {
  const closed = { ...january, closed_through: '2026-12-31' };
  const sent = open('/books', {
    ...office,
    [STATEMENT]: [january, january, closed],
    [CLOSE]: closed,
  });
  await press('The month before');
  await screen.findByRole('heading', { name: 'December 2026' });
  await press('Close this month');
  await pressLast('Close this month');
  await screen.findByText('This month is closed.');
  expect(sent.map(({ path, input }) => [path, input])).toEqual([
    [CLOSE, { merchant_id: 'mer_1', through: '2026-12-31' }],
  ]);
});

it('lets only those who may write in the books close them', async () => {
  const me = { ...keeper, permissions: [{ permission: 'money.view' }] };
  open('/books?month=2026-12', { ...office, '/api/v1/me': me });
  await screen.findByText('Fees of Stripe');
  expect(screen.queryByRole('button', { name: 'Close this month' })).toBeNull();
});

it('goes to the books of another merchant, and to the next month', async () => {
  const merchants = [...january.merchants, { merchant_id: 'mer_2', name: 'Bay' }];
  const bays = { ...january, merchants, merchant_id: 'mer_2', earned: [], standing: [] };
  open('/books?month=2027-01', {
    ...office,
    [STATEMENT]: { ...january, merchants },
    [`${STATEMENT}?merchant_id=mer_2&from=2027-01-01&until=2027-01-31`]: bays,
    [`${STATEMENT}?merchant_id=mer_2&from=2027-02-01&until=2027-02-28`]: {
      ...bays,
      earned: january.earned,
    },
    [PAYOUTS]: { ...atStripe, read_until: null, items: [] },
  });
  expect(await screen.findByText('Between studios: Bay')).toBeTruthy();
  fireEvent.change(await screen.findByLabelText('Whose books'), { target: { value: 'mer_2' } });
  expect(await screen.findByText('Nothing happened with money in this month.')).toBeTruthy();
  expect(await screen.findByText('No account at Stripe is connected here.')).toBeTruthy();
  await press('The next month');
  expect(await screen.findByText('Classes and sessions')).toBeTruthy();
  expect(screen.getByRole('heading', { name: 'February 2027' })).toBeTruthy();
});

it('reads the books in Spanish', async () => {
  open('/books', office, { language: 'es' });
  expect(await screen.findByText('Clases y sesiones')).toBeTruthy();
  expect((await items())[1]).toContain('el banco lo devolvió');
});

const seller: Schemas['Me'] = { ...ana, permissions: [{ permission: 'sales.create' }] };
const count = (
  id: string,
  counted: number,
  banked: number,
  note: string | null,
): Schemas['CashCounted'] => ({
  cash_count_id: id,
  at: '2027-01-04T23:00:00Z',
  by_name: 'Ana Diaz',
  expected: 10_000,
  counted,
  banked,
  note,
});
const drawer: Schemas['CashDrawer'] = { currency: 'USD', expected: 12_000, items: [] };
const desk = { '/api/v1/me': seller, '/api/v1/places': { items: [bay] }, [CASH]: drawer };

it('counts the cash, and takes some to the bank', async () => {
  const after = { ...drawer, expected: 2_000, items: [count('csh_1', 11_950, 9_950, 'Coins')] };
  const sent = open('/cash', { ...desk, [CASH]: [drawer, after], [COUNT]: after });
  await screen.findByText('By the books there should be $120.00 in it.');
  expect(screen.getByText('It was never counted.')).toBeTruthy();
  await press('Count the cash');
  await type('How much is in it, in USD', 'much');
  await pressLast('Count the cash');
  expect(sent).toEqual([]);
  await type('How much is in it, in USD', '119.50');
  await type('Taken out for the bank, in USD', '99.50');
  await type('Note', 'Coins');
  await pressLast('Count the cash');
  await screen.findByText('By the books there should be $20.00 in it.');
  expect(sent.map(({ input }) => input)).toEqual([
    {
      studio_id: bay.studio.studio_id,
      expected: 12_000,
      counted: 11_950,
      banked: 9_950,
      note: 'Coins',
    },
  ]);
});

it('says how each count ended', async () => {
  const all = [
    count('csh_3', 10_000, 0, null),
    count('csh_2', 9_000, 5_000, 'Tea'),
    count('csh_1', 10_100, 0, null),
  ];
  open('/cash', { ...desk, [CASH]: { ...drawer, items: all } });
  const said = (await items()).map((one) => one.split('Jan 4')[0]);
  expect(said).toEqual([
    '$100.00 was in it · as it should be',
    '$90.00 was in it · $10.00 was missing · $50.00 went to the bank',
    '$101.00 was in it · $1.00 too much',
  ]);
});

it('keeps what was typed when more is taken out than there was', async () => {
  const no = refused('wrong_fields', [{ field: 'banked', code: 'wrong_form' }]);
  open('/cash', { ...desk, [COUNT]: no });
  await press('Count the cash');
  await type('How much is in it, in USD', '1');
  await type('Taken out for the bank, in USD', '2');
  await pressLast('Count the cash');
  await waitFor(() => {
    expect(screen.getByLabelText(/^Taken out/).getAttribute('aria-invalid')).toBe('true');
  });
});

it('shows the drawer to a bookkeeper, who does not count', async () => {
  open('/cash', { ...desk, '/api/v1/me': keeper });
  await screen.findByText('By the books there should be $120.00 in it.');
  expect(screen.queryByRole('button', { name: 'Count the cash' })).toBeNull();
});
