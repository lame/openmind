// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const boss: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'sales.create' }, { permission: 'money.refund' }],
};
const terms = { type: 'gift_card', choices: [5_000], custom: null, lasts: { type: 'forever' } };
const offer = {
  product_id: 'prd_1',
  merchant_id: 'mer_1',
  terms,
  copy: { en: { name: 'Gift card', summary: '' } },
  coverage: [],
  currency: 'USD',
  price: null,
  new_client_price: null,
  tax_mode: 'none',
  tax_rate_millionths: 0,
};
const line = {
  order_line_id: 'l1',
  product_id: 'prd_1',
  name: { en: 'Gift card' },
  gives: { type: 'gift_card' },
  quantity: 1,
  unit: 5_000,
  discount: 0,
  tax: 0,
  total: 5_000,
  refunded: 0,
  gift_card: { gift_card_id: 'gft_1', state: 'active', stopped: false, last_day: null },
};
const paid = {
  order_id: 'ord_1',
  at_desk: true,
  number: 7,
  studio_id: 'stu_1',
  time_zone: 'America/New_York',
  state: 'paid',
  buyer_id: 'per_5',
  buyer_name: 'Eve Hill',
  currency: 'USD',
  subtotal: 5_000,
  discount: 0,
  tax: 0,
  tip: 0,
  tip_refunded: 0,
  total: 5_000,
  created_at: '2027-01-05T14:00:00Z',
  paid_at: '2027-01-05T14:01:00Z',
  lines: [line],
  payments: [
    {
      payment_id: 'pay_1',
      with: 'cash',
      amount: 5_000,
      refunded: 0,
      taken_back: 0,
      paid_back_there: 0,
      stopped: false,
    },
  ],
  still_booked: 0,
  refunds: [],
};
const unpaid = { ...paid, state: 'open', paid_at: null, payments: [] };
const credit = (left: number) => ({
  items: [{ merchant_id: 'mer_1', studio_ids: ['stu_1'], currency: 'USD', left, moves: [] }],
});
const START = '/api/v1/desk/sale/start';
const PAY = '/api/v1/desk/sale/pay';
const REFUND = '/api/v1/money/refund';
const desk = {
  '/api/v1/me': boss,
  '/api/v1/places': { items: [bay] },
  '/api/v1/desk/products': { items: [offer] },
  '/api/v1/desk/sale': paid,
  [START]: unpaid,
  [PAY]: paid,
  [REFUND]: {},
};
const inputs = (sent: readonly { path: string; input: unknown }[], path: string) =>
  sent.filter((one) => one.path === path).map(({ input }) => input);

it('sells gift cards by what they are worth', async () => {
  const both = { ...terms, custom: { least: 1_000, most: 9_000 } };
  const sent = open('/sell', {
    ...desk,
    '/api/v1/desk/products': { items: [{ ...offer, terms: both }] },
  });
  for (const amount of ['50', '20', '50']) {
    await press('Choose an amount: Gift card');
    await type('What it is worth, in USD', amount);
    await press('Add');
  }
  expect(await screen.findByText('Gift card $50.00 × 2')).toBeTruthy();
  await press('One less of Gift card $20.00');
  await press('Work out the total');
  expect(inputs(sent, START)).toMatchObject([
    { lines: [{ product_id: 'prd_1', quantity: 2, amount: 5_000 }] },
  ]);
});

it('takes credit that is enough, or some of it', async () => {
  const enough = { ...desk, '/api/v1/desk/sale': unpaid, '/api/v1/people/credit': credit(5_000) };
  const sent = open('/sales/ord_1', enough);
  await screen.findByRole('option', { name: 'Their credit' });
  fireEvent.change(screen.getByLabelText('How they paid'), { target: { value: 'credit' } });
  await press('They paid $50.00');
  expect(inputs(sent, PAY)).toMatchObject([{ payments: [{ with: 'credit', amount: 5_000 }] }]);
  cleanup();
  const some = open('/sales/ord_1', { ...enough, '/api/v1/people/credit': credit(2_000) });
  await press('They paid in several ways');
  expect(await screen.findByText('They have $20.00 of credit.')).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'Their credit' })).toBeNull();
  await type('Their credit', '20');
  await type('Cash', '30');
  await pressLast('They paid $50.00');
  expect(inputs(some, PAY)).toMatchObject([
    {
      payments: [
        { with: 'cash', amount: 3_000 },
        { with: 'credit', amount: 2_000 },
      ],
    },
  ]);
});

it('pays a gift card back as a whole, as credit if they like', async () => {
  const sent = open('/sales/ord_1', desk);
  await press('Pay back: Gift card');
  await type('How much, in USD', '20');
  await type('Why', 'Two of them');
  expect(screen.getByText(/Give them the money yourself/)).toBeTruthy();
  fireEvent.change(screen.getByLabelText('How it goes back'), { target: { value: 'credit' } });
  expect(screen.getByText(/Do not give them any money/)).toBeTruthy();
  expect(screen.queryByText(/Give them the money yourself/)).toBeNull();
  await press('Pay back');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('How much, in USD', '50');
  await press('Pay back');
  expect(inputs(sent, REFUND)).toMatchObject([{ amount: 5_000, back_to: 'credit' }]);
});

it('does not pay a used gift card back, and shows no code to who only sees sales', async () => {
  const used = { ...line, gift_card: { ...line.gift_card, state: 'used' } };
  open('/sales/ord_1', { ...desk, '/api/v1/desk/sale': { ...paid, lines: [used] } });
  expect(await screen.findByText('used')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Pay back|Show the code/ })).toBeNull();
  cleanup();
  const viewer = { ...ana, permissions: [{ permission: 'money.view' }] };
  open('/sales/ord_1', { ...desk, '/api/v1/me': viewer });
  expect(await screen.findByRole('heading', { name: 'How it was paid' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Show the code' })).toBeNull();
});

it('says that what was paid with credit is credit again, and what is still to pay back', async () => {
  const payments = [
    {
      payment_id: 'pay_1',
      with: 'credit',
      amount: 2_000,
      refunded: 0,
      taken_back: 0,
      paid_back_there: 0,
      stopped: false,
    },
    {
      payment_id: 'pay_2',
      with: 'cash',
      amount: 3_000,
      refunded: 0,
      taken_back: 0,
      paid_back_there: 0,
      stopped: false,
    },
  ];
  open('/sales/ord_1', { ...desk, '/api/v1/desk/sale': { ...paid, payments } });
  await press('Pay back: Gift card');
  expect(await screen.findByText(/Do not give them any money/)).toBeTruthy();
  expect(screen.getByText(/Another payment paid \$30.00 of it/)).toBeTruthy();
  // Credit never becomes money again.
  expect(screen.queryByRole('option', { name: 'In cash' })).toBeNull();
});

it('shows what a bank took back, and lets it count again once that is settled', async () => {
  const [cash] = paid.payments;
  const payments = [{ ...cash, with: 'card', taken_back: 5_000, stopped: true }];
  const SETTLE = '/api/v1/money/dispute/settle';
  const sale = {
    ...desk,
    '/api/v1/desk/sale': { ...paid, payments, still_booked: 3 },
    [SETTLE]: paid,
  };
  const sent = open('/sales/ord_1', sale);
  expect(await screen.findByText('Their bank took $50.00 back')).toBeTruthy();
  expect(screen.getByText(/Visits to come that it already paid for: 3/)).toBeTruthy();
  // There is nothing left of it to pay back.
  expect(screen.queryByRole('button', { name: /Pay back/ })).toBeNull();
  await press('Settle it');
  await type('Why', 'Paid in cash');
  await pressLast('Settle it');
  expect(inputs(sent, SETTLE)).toEqual([
    { order_id: 'ord_1', payment_id: 'pay_1', reason: 'Paid in cash' },
  ]);
  cleanup();
  const viewer = { ...ana, permissions: [{ permission: 'money.view' }] };
  open('/sales/ord_1', { ...sale, '/api/v1/me': viewer });
  expect(await screen.findByText(/stands still until this is settled/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Settle it' })).toBeNull();
});

it('shows what was paid back at Stripe itself, and does not offer it again', async () => {
  const [cash] = paid.payments;
  const payments = [{ ...cash, with: 'card', paid_back_there: 5_000 }];
  open('/sales/ord_1', { ...desk, '/api/v1/desk/sale': { ...paid, payments } });
  expect(await screen.findByText('$50.00 was paid back in Stripe’s own pages')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Pay back/ })).toBeNull();
});

it('keeps the code of what was bought on the web for its buyer', async () => {
  open('/sales/ord_1', { ...desk, '/api/v1/desk/sale': { ...paid, at_desk: false } });
  expect(await screen.findByRole('button', { name: 'Pay back: Gift card' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Show the code' })).toBeNull();
});
