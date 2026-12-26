// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, pressLast, refused, type } from '../../testing/screen.tsx';
import { discountOf } from './wares.tsx';

afterEach(cleanup);

const seller: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'sales.create' }, { permission: 'people.view' }],
};
const boss: Schemas['Me'] = {
  ...seller,
  permissions: [...seller.permissions, { permission: 'money.refund' }],
};
const offer = (product_id: string, name: string, price: number): Schemas['Offer'] => ({
  product_id,
  merchant_id: 'mer_1',
  terms: { type: 'retail' },
  copy: { en: { name, summary: '' } },
  coverage: [],
  currency: 'USD',
  price,
  new_client_price: null,
  tax_mode: 'exclusive',
  tax_rate_millionths: 0,
});
const eve = {
  person_id: 'per_5',
  given_name: 'Eve',
  family_name: 'Hill',
};
const eveRecord = {
  person_id: 'per_5',
  details: { given_name: 'Eve', family_name: 'Hill' },
  contacts: [],
  guardians: [],
  dependents: [
    { person_id: 'per_6', given_name: 'Kit', family_name: 'Hill', can_book: true, can_pay: true },
  ],
  levels: [],
  tag_ids: [],
  archived: false,
  is_staff: false,
  version: 1,
};
const line: Schemas['OrderLineInfo'] = {
  order_line_id: 'l1',
  product_id: 'prd_1',
  name: { en: 'Ten visits' },
  gives: { type: 'pass' },
  for_person_id: 'per_5',
  quantity: 1,
  unit: 10_000,
  discount: 1_000,
  tax: 900,
  total: 9_900,
  refunded: 0,
};
const started: Schemas['OrderInfo'] = {
  order_id: 'ord_1',
  number: 7,
  studio_id: 'stu_1',
  state: 'open',
  buyer_id: 'per_5',
  buyer_name: 'Eve Hill',
  currency: 'USD',
  subtotal: 10_000,
  discount: 1_000,
  tax: 900,
  tip: 200,
  tip_refunded: 0,
  total: 10_100,
  created_at: '2027-01-05T14:00:00Z',
  paid_at: null,
  lines: [line],
  payments: [],
  refunds: [],
};
const paid: Schemas['OrderInfo'] = {
  ...started,
  state: 'paid',
  paid_at: '2027-01-05T14:01:00Z',
  payments: [
    { payment_id: 'pay_1', with: 'cash', amount: 4_000, refunded: 0 },
    { payment_id: 'pay_2', with: 'external', amount: 6_100, refunded: 0 },
  ],
};
const START = '/api/v1/desk/sale/start';
const PAY = '/api/v1/desk/sale/pay';
const REFUND = '/api/v1/money/refund';
const ONE = '/api/v1/desk/sale';
const counter = {
  '/api/v1/me': seller,
  '/api/v1/studios': { items: [bay.studio] },
  '/api/v1/desk/products': {
    items: [offer('prd_1', 'Ten visits', 10_000), offer('prd_2', 'Mat', 3_000)],
  },
  '/api/v1/people': { items: [eve], next: null },
  '/api/v1/people/one': eveRecord,
  [START]: started,
  [PAY]: paid,
  [ONE]: paid,
};
const inputs = (sent: readonly { path: string; input: unknown }[], path: string) =>
  sent.filter((one) => one.path === path).map(({ input }) => input);
const shown = async () => (await screen.findAllByRole('listitem')).map((one) => one.textContent);

it('sells to a client, for someone they look after', async () => {
  const sent = open('/sell', counter);
  await type('Name, email or phone', 'eve');
  await press('Search');
  await press('Add Ten visits');
  await press('Choose');
  // What was picked before anyone said who it is for stays.
  await screen.findByRole('button', { name: 'Someone else' });
  await press('Add Mat');
  await press('Add Mat');
  await press('One less of Mat');
  fireEvent.change(await screen.findByLabelText('Who gets it'), { target: { value: 'per_6' } });
  await type('Discount, in USD or percent', '10%');
  await type('Tip, in USD', '2');
  await press('Work out the total');
  await press('They paid $101.00');
  expect(inputs(sent, START)).toEqual([
    {
      studio_id: 'stu_1',
      buyer_id: 'per_5',
      lines: [
        { product_id: 'prd_1', quantity: 1, for_person_id: 'per_6' },
        { product_id: 'prd_2', quantity: 1, for_person_id: 'per_6' },
      ],
      discount: { type: 'percent', bps: 1_000 },
      tip: 200,
    },
  ]);
  expect(inputs(sent, PAY)).toEqual([
    { order_id: 'ord_1', payments: [{ with: 'cash', amount: 10_100 }] },
  ]);
  // Then the sale is shown, as anyone finds it later.
  expect(await screen.findByRole('heading', { name: 'Sale 7' })).toBeTruthy();
});

it('keeps what was picked when something is changed after all', async () => {
  const sent = open('/sell', { ...counter, '/api/v1/desk/sale/drop': {} });
  await press('Add Mat');
  await press('Work out the total');
  await press('Change something');
  expect(await screen.findByRole('button', { name: 'One less of Mat' })).toBeTruthy();
  expect(inputs(sent, '/api/v1/desk/sale/drop')).toEqual([{ order_id: 'ord_1' }]);
});

it('says in words what the server marks on a line', async () => {
  const wrong = refused('wrong_fields', [
    { field: 'lines.for_person_id', code: 'wrong_form' },
    { field: 'discount', code: 'wrong_form' },
  ]);
  const sent = open('/sell', { ...counter, [START]: wrong });
  await press('Add Ten visits');
  await type('Discount, in USD or percent', 'ten');
  await press('Work out the total');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(inputs(sent, START)).toEqual([]);
  await type('Discount, in USD or percent', '200');
  await press('Work out the total');
  expect(await screen.findByText(/One of these needs to know who gets it/)).toBeTruthy();
});

it('takes money in several ways', async () => {
  const sent = open('/sales/ord_1', { ...counter, [ONE]: started });
  expect(await shown()).toEqual([
    'Ten visits · $90.00instead of $100.00',
    'Tax · $9.00',
    'Tip · $2.00',
    'Total · $101.00',
  ]);
  await press('They paid in several ways');
  await pressLast('They paid $101.00');
  expect(inputs(sent, PAY)).toEqual([]);
  await type('Cash', '40');
  await type('Card machine, or another way', '61');
  await pressLast('They paid $101.00');
  await screen.findByRole('button', { name: 'They paid in several ways' });
  expect(inputs(sent, PAY)).toEqual([
    {
      order_id: 'ord_1',
      payments: [
        { with: 'cash', amount: 4_000 },
        { with: 'external', amount: 6_100 },
      ],
    },
  ]);
});

it('gives what costs nothing without asking for money', async () => {
  const free = { ...started, tax: 0, tip: 0, discount: 10_000, total: 0 };
  const sent = open('/sales/ord_1', { ...counter, [ONE]: free });
  await press('Give it to them');
  expect(inputs(sent, PAY)).toEqual([{ order_id: 'ord_1', payments: [] }]);
});

it('pays back, and asks what becomes of the pass', async () => {
  const sent = open('/sales/ord_1', { ...counter, '/api/v1/me': boss, [REFUND]: {} });
  await press('Pay back: Ten visits');
  // As much as came with the first payment.
  expect(await screen.findByDisplayValue('40.00')).toBeTruthy();
  await type('Why', 'Moved away');
  await press('Pay back');
  expect(inputs(sent, REFUND)).toEqual([]);
  fireEvent.click(await screen.findByLabelText('It ends'));
  await press('Pay back');
  expect(await screen.findByRole('button', { name: 'Pay back: Tip' })).toBeTruthy();
  expect(inputs(sent, REFUND)).toEqual([
    {
      order_id: 'ord_1',
      order_line_id: 'l1',
      payment_id: 'pay_1',
      amount: 4_000,
      back_to: 'original',
      after: 'ends',
      reason: 'Moved away',
    },
  ]);
});

it('offers no money back to someone who may not give it, and says what went back', async () => {
  const refund: Schemas['RefundInfo'] = {
    refund_id: 'ref_1',
    payment_id: 'pay_1',
    order_line_id: 'l1',
    amount: 4_000,
    back_to: 'cash',
    state: 'failed',
    at: '2027-01-06T14:00:00Z',
  };
  open('/sales/ord_1', { ...counter, [ONE]: { ...paid, refunds: [refund] } });
  expect(await screen.findByText(/\$40.00 · did not arrive/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Pay back/ })).toBeNull();
});

it('lists what members owe, and the sales page by page', async () => {
  const bill = { ...started, order_id: 'ord_9', number: 9, state: 'awaiting_payment' };
  const many = Array.from({ length: 50 }, (_, place) => ({
    ...paid,
    order_id: `ord_${100 - place}`,
    number: 100 - place,
  }));
  open('/sales', {
    ...counter,
    '/api/v1/desk/owed': { items: [bill] },
    '/api/v1/desk/sales': { items: many },
    '/api/v1/desk/sales?studio_id=stu_1&below=51': { items: [paid] },
  });
  expect(await screen.findByText(/Waits to be paid/)).toBeTruthy();
  await press('Older ones');
  expect(await screen.findByRole('link', { name: 'Sale 7' })).toBeTruthy();
  expect(screen.queryByText(/Waits to be paid/)).toBeNull();
  await press('The newest');
  expect(await screen.findByRole('link', { name: 'Sale 100' })).toBeTruthy();
});

it('has nothing for someone who may not sell here', async () => {
  open('/sell', { ...counter, '/api/v1/me': ana });
  expect(await screen.findByText(/no open studio where you can do this/)).toBeTruthy();
});

it('reads a discount as an amount or as percent', () => {
  expect(discountOf('5.50', 'USD')).toEqual({ type: 'amount', amount: 550 });
  expect(discountOf('12.5 %', 'USD')).toEqual({ type: 'percent', bps: 1_250 });
  for (const no of ['0', '0%', '101%', '1.005%', '5.005', 'half']) {
    expect(discountOf(no, 'USD')).toBeNull();
  }
});
