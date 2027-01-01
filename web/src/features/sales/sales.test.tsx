// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, LOST, open, press, pressLast, refused, type } from '../../testing/screen.tsx';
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
  price: cents(price),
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
  unit: cents(10_000),
  discount: cents(1_000),
  tax: cents(900),
  total: cents(9_900),
  refunded: cents(0),
};
const started: Schemas['OrderInfo'] = {
  order_id: 'ord_1',
  at_desk: true,
  number: 7,
  studio_id: 'stu_1',
  time_zone: 'America/New_York',
  state: 'open',
  buyer_id: 'per_5',
  buyer_name: 'Eve Hill',
  currency: 'USD',
  subtotal: cents(10_000),
  discount: cents(1_000),
  tax: cents(900),
  tip: cents(200),
  tip_refunded: cents(0),
  total: cents(10_100),
  created_at: '2027-01-05T14:00:00Z',
  paid_at: null,
  lines: [line],
  payments: [],
  still_booked: 0,
  refunds: [],
};
const paid: Schemas['OrderInfo'] = {
  ...started,
  state: 'paid',
  paid_at: '2027-01-05T14:01:00Z',
  payments: [
    {
      payment_id: 'pay_1',
      with: 'cash',
      amount: cents(4_000),
      refunded: cents(0),
      taken_back: cents(0),
      paid_back_there: cents(0),
      stopped: false,
    },
    {
      payment_id: 'pay_2',
      with: 'external',
      amount: cents(6_100),
      refunded: cents(0),
      taken_back: cents(0),
      paid_back_there: cents(0),
      stopped: false,
    },
  ],
};
const START = '/api/v1/desk/sale/start';
const PAY = '/api/v1/desk/sale/pay';
const REFUND = '/api/v1/money/refund';
const ONE = '/api/v1/desk/sale';
const counter = {
  '/api/v1/me': seller,
  '/api/v1/places': { items: [bay] },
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
  await type('Discount, in USD or percent, or a code', '10%');
  await type('Tip, in USD', '2');
  await press('Work out the total');
  await press('They paid $101.00');
  expect(inputs(sent, START)).toEqual([
    {
      studio_id: 'stu_1',
      buyer_id: 'per_5',
      lines: [
        { product_id: 'prd_1', quantity: 1, amount: null, for_person_id: 'per_6' },
        { product_id: 'prd_2', quantity: 1, amount: null, for_person_id: 'per_6' },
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
  await type('Tip, in USD', '2');
  await press('Work out the total');
  await press('Change something');
  expect(await screen.findByDisplayValue('2')).toBeTruthy();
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
  await type('Discount, in USD or percent, or a code', 'te');
  await press('Work out the total');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(inputs(sent, START)).toEqual([]);
  await type('Discount, in USD or percent, or a code', '200');
  await press('Work out the total');
  expect(await screen.findByText(/One of these needs to know who gets it/)).toBeTruthy();
});

it('says how much the desk takes off by itself, to who may take off no more', async () => {
  const rules = { '/api/v1/studios/desk-rules': { rules: { discount_most: 1_250 }, version: 1 } };
  open('/sell', { ...counter, ...rules });
  await press('Add Mat');
  expect(await screen.findByText(/up to 12.5%. More takes a manager/)).toBeTruthy();
  cleanup();
  const manager = {
    ...seller,
    permissions: [...seller.permissions, { permission: 'passes.adjust' }],
  };
  open('/sell', { ...counter, ...rules, '/api/v1/me': manager });
  await press('Add Mat');
  expect(await screen.findByText(/Leave it empty for none/)).toBeTruthy();
  expect(screen.queryByText(/More takes a manager/)).toBeNull();
});

it('asks who buys when a code has a limit for each client', async () => {
  const wrong = refused('wrong_fields', [{ field: 'buyer_id', code: 'missing' }]);
  const sent = open('/sell', { ...counter, [START]: wrong });
  await press('Add Mat');
  await type('Discount, in USD or percent, or a code', 'summer');
  await press('Work out the total');
  expect(await screen.findByText(/Say who buys/)).toBeTruthy();
  const discount = { type: 'code', code: 'summer' };
  expect(inputs(sent, START)).toMatchObject([{ buyer_id: null, discount }]);
  // The code is still there for whoever is picked then.
  await type('Name, email or phone', 'eve');
  await press('Search');
  await press('Choose');
  await screen.findByRole('button', { name: 'Someone else' });
  await press('Work out the total');
  await waitFor(() => {
    expect(inputs(sent, START)[1]).toMatchObject({ buyer_id: 'per_5', discount });
  });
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
    amount: cents(4_000),
    back_to: 'cash',
    state: 'failed',
    at: '2027-01-06T14:00:00Z',
  };
  open('/sales/ord_1', { ...counter, [ONE]: { ...paid, refunds: [refund] } });
  expect(await screen.findByText(/\$40.00 · did not arrive/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /Pay back/ })).toBeNull();
});

it('says who brought the buyer, and what became of their credit', async () => {
  const by = { person_id: 'per_9', name: 'Cy Lee', reward: 2_000, state: 'rewarded' } as const;
  open('/sales/ord_1', { ...counter, [ONE]: { ...paid, brought_by: by } });
  const link = await screen.findByRole('link', { name: 'Brought by Cy Lee' });
  expect(link.getAttribute('href')).toBe('/clients/per_9');
  expect(screen.getByText(/· \$20.00 of credit given$/)).toBeTruthy();
});

const SALES = '/api/v1/desk/sales';
const FIND = 'Number of the sale, or name, email or phone of who bought';
const DAYS = '/api/v1/desk/sales/days';
const nothingUnpaid = {
  '/api/v1/desk/owed': { items: [] },
  '/api/v1/desk/sales/unfinished': { items: [] },
};
const sold = (day: string, sales: number, total: number, back = 0): Schemas['SalesDay'] => ({
  day,
  currency: 'USD',
  sales,
  total: cents(total),
  paid_back: cents(back),
});

it('begins with today: what it brought in, and its sales page by page', async () => {
  const many = Array.from({ length: 50 }, (_, place) => ({
    ...paid,
    order_id: `ord_${100 - place}`,
    number: 100 - place,
  }));
  open('/sales', {
    ...counter,
    ...nothingUnpaid,
    [`${DAYS}?studio_id=stu_1&from=2027-01-05&to=2027-01-05`]: {
      items: [sold('2027-01-05', 51, 51_050, 2_000)],
    },
    [`${SALES}?studio_id=stu_1&on=2027-01-05`]: { items: many },
    [`${SALES}?studio_id=stu_1&on=2027-01-05&below=51`]: { items: [paid] },
  });
  expect(await screen.findByText('51 sales · $510.50')).toBeTruthy();
  expect(screen.getByText('$20.00 was paid back')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Day after' })).toBeNull();
  expect(screen.getByRole('link', { name: 'Unpaid' })).toBeTruthy();
  await press('Older ones');
  expect(await screen.findByRole('link', { name: 'Sale 7' })).toBeTruthy();
  await press('The newest');
  expect(await screen.findByRole('link', { name: 'Sale 100' })).toBeTruthy();
});

it('says how many are unpaid, and lists what was left at the desk before what clients owe', async () => {
  const bill = { ...started, order_id: 'ord_9', number: 9, state: 'awaiting_payment' };
  open('/sales?show=unpaid', {
    ...counter,
    '/api/v1/desk/owed': { items: [bill] },
    '/api/v1/desk/sales/unfinished': { items: [started] },
  });
  const tab = await screen.findByRole('link', { name: 'Unpaid (2)' });
  expect(tab.getAttribute('aria-current')).toBe('page');
  expect(screen.getByRole('link', { name: 'Today' }).getAttribute('aria-current')).toBeNull();
  const headings = screen.getAllByRole('heading', { level: 2 });
  expect(headings.map((one) => one.textContent)).toEqual(['Begun at the desk', 'What clients owe']);
  const links = screen.getAllByRole('link', { name: /^Sale / });
  expect(links.map((one) => one.getAttribute('href'))).toEqual(['/sales/ord_1', '/sales/ord_9']);
});

it('still lists what clients owe when it can’t read what was left at the desk', async () => {
  const bill = { ...started, order_id: 'ord_9', number: 9, state: 'awaiting_payment' };
  open('/sales?show=unpaid', { ...counter, '/api/v1/desk/owed': { items: [bill] } });
  expect(await screen.findByRole('link', { name: 'Sale 9' })).toBeTruthy();
});

it('says so when everything is paid', async () => {
  open('/sales?show=unpaid', { ...counter, ...nothingUnpaid });
  expect(await screen.findByText('Everything is paid.')).toBeTruthy();
});

it('goes from a month to one of its days and back', async () => {
  open('/sales?show=all', {
    ...counter,
    ...nothingUnpaid,
    [`${DAYS}?studio_id=stu_1&from=2027-01-01&to=2027-01-31`]: {
      items: [sold('2027-01-04', 2, 5_000), sold('2027-01-02', 1, 1_001)],
    },
    [`${DAYS}?studio_id=stu_1&from=2026-12-01&to=2026-12-31`]: { items: [] },
    [`${DAYS}?studio_id=stu_1&from=2027-01-04&to=2027-01-04`]: {
      items: [sold('2027-01-04', 2, 5_000)],
    },
    [`${SALES}?studio_id=stu_1&on=2027-01-04`]: { items: [paid] },
  });
  expect(await screen.findByText('3 sales · $60.01')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Month after' })).toBeNull();
  await press('Month before');
  expect(await screen.findByText('Nothing was sold in this month.')).toBeTruthy();
  await press('Month after');
  fireEvent.click(await screen.findByRole('link', { name: 'Monday, January 4' }));
  expect(await screen.findByRole('link', { name: 'Sale 7' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Day after' })).toBeTruthy();
  fireEvent.click(screen.getByRole('link', { name: 'All of January 2027' }));
  expect(await screen.findByText('3 sales · $60.01')).toBeTruthy();
});

it('adds up no amounts of two currencies', async () => {
  open('/sales?show=all', {
    ...counter,
    ...nothingUnpaid,
    [DAYS]: {
      items: [sold('2027-01-04', 2, 5_000), { ...sold('2027-01-04', 1, 700), currency: 'EUR' }],
    },
  });
  expect(await screen.findAllByText('2 sales · $50.00')).toHaveLength(2);
  expect(screen.getAllByText('1 sale · €7.00')).toHaveLength(2);
});

it('finds a sale by its number or its buyer', async () => {
  open('/sales?show=all', {
    ...counter,
    ...nothingUnpaid,
    [DAYS]: { items: [] },
    [`${SALES}?studio_id=stu_1&search=Eve`]: { items: [paid] },
    [`${SALES}?studio_id=stu_1&search=8`]: { items: [] },
  });
  await type(FIND, 'Eve');
  await press('Search');
  expect(await screen.findByRole('link', { name: 'Sale 7' })).toBeTruthy();
  await type(FIND, '8');
  await press('Search');
  expect(await screen.findByText('No paid sale was found.')).toBeTruthy();
  await press('Back to the months');
  expect(await screen.findByText('Nothing was sold in this month.')).toBeTruthy();
});

it('has nothing for someone who may not sell here', async () => {
  open('/sell', { ...counter, '/api/v1/me': ana });
  expect(await screen.findByText(/no open studio where you can do this/)).toBeTruthy();
});

it('reads a discount as an amount or as percent', () => {
  expect(discountOf('5.50', 'USD')).toEqual({ type: 'amount', amount: 550 });
  expect(discountOf('12.5 %', 'USD')).toEqual({ type: 'percent', bps: 1_250 });
  expect(discountOf('Summer-10', 'USD')).toEqual({ type: 'code', code: 'Summer-10' });
  for (const no of ['0', '0%', '101%', '1.005%', '5.005', 'ab', '10 off']) {
    expect(discountOf(no, 'USD')).toBeNull();
  }
});

it('pays back no more than came with the payment that is picked', async () => {
  const sent = open('/sales/ord_1', { ...counter, '/api/v1/me': boss, [REFUND]: {} });
  await press('Pay back: Ten visits');
  expect(await screen.findByText('At most $40.00.')).toBeTruthy();
  fireEvent.change(await screen.findByLabelText('Of which payment'), {
    target: { value: 'pay_2' },
  });
  expect(await screen.findByDisplayValue('61.00')).toBeTruthy();
  await type('How much, in USD', '61.01');
  await type('Why', 'Moved away');
  fireEvent.click(await screen.findByLabelText(/They keep it/));
  await press('Pay back');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  expect(inputs(sent, REFUND)).toEqual([]);
});

it('does not pay back twice when an answer was lost and the form is opened again', async () => {
  const sent = open('/sales/ord_1', { ...counter, '/api/v1/me': boss, [REFUND]: [LOST, {}, {}] });
  const payBack = async (amount: string) => {
    await press('Pay back: Tip');
    await type('How much, in USD', amount);
    await type('Why', 'By mistake');
    await press('Pay back');
  };
  await payBack('1');
  await screen.findByRole('alert');
  await press('Cancel');
  await payBack('1');
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
  // That one arrived, so the same again is meant as another one.
  await payBack('1');
  await waitFor(() => {
    expect(inputs(sent, REFUND)).toHaveLength(3);
  });
  const [lost, again, another] = sent.map(({ key }) => key);
  expect(again).toBe(lost);
  expect(another).not.toBe(lost);
});

it('says what is only for some people, and that someone is archived', async () => {
  const tagged = { ...offer('prd_3', 'For teachers', 0), price: null };
  const gone = refused('wrong_fields', [
    { field: 'buyer_id', code: 'wrong_form' },
    { field: 'lines.for_person_id', code: 'wrong_form' },
  ]);
  open('/sell?person=per_5', {
    ...counter,
    '/api/v1/desk/products': { items: [tagged] },
    [START]: gone,
  });
  expect(await screen.findByText(/For teachers · only for people with a tag/)).toBeTruthy();
  await press('Add For teachers');
  await press('Work out the total');
  expect(await screen.findByText(/This client is archived/)).toBeTruthy();
  expect(screen.queryByText(/needs to know who gets it/)).toBeNull();
});

it('still shows the sales of a studio that has closed, and sells nothing there', async () => {
  const closed = {
    ...counter,
    '/api/v1/places': { items: [{ ...bay, state: 'closed' }] },
    ...nothingUnpaid,
    [DAYS]: { items: [] },
    [SALES]: { items: [paid] },
  };
  open('/sales', closed);
  // At nine in the morning in New York, wherever this is read.
  expect(await screen.findByText(/Jan 5, 2027, 9:01/)).toBeTruthy();
  cleanup();
  open('/sell', closed);
  expect(await screen.findByText(/no open studio where you can do this/)).toBeTruthy();
});

it('lets go of the bill of a session, for who may', async () => {
  const bill: Schemas['OrderInfo'] = {
    ...started,
    at_desk: false,
    state: 'awaiting_payment',
    session_at: '2027-01-08T14:00:00Z',
    pay_by: '2027-01-23',
  };
  const path = '/api/v1/desk/bill/let-go';
  const answers = { ...counter, [ONE]: bill, [path]: {} };
  open('/sales/ord_1', answers);
  expect(await screen.findByText('to be paid by January 23, 2027')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Let go of it' })).toBeNull();
  cleanup();

  const may = [...seller.permissions, { permission: 'passes.adjust' }];
  const sent = open('/sales/ord_1', { ...answers, '/api/v1/me': { ...seller, permissions: may } });
  await press('Let go of it');
  await pressLast('Let go of it');
  await waitFor(() => {
    expect(inputs(sent, path)).toEqual([{ order_id: 'ord_1' }]);
  });
});
