// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { ana, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const card = {
  card_id: 'pmt_1',
  merchant_id: 'mer_1',
  brand: 'visa',
  last4: '4242',
  expires: '2029-04',
  is_in_use: true,
};
const membership = {
  membership_id: 'mbs_1',
  person_id: 'per_1',
  payer_id: 'per_1',
  product_id: 'prd_1',
  name: { en: 'Every day' },
  state: 'active',
  price: 12_000,
  every: { type: 'months', count: 1 },
  freeze_policy: { type: 'never' },
  started_on: '2027-01-05',
  next_bill_on: '2027-02-05',
  end_on: null,
  owed: [],
  is_on_hold: false,
  card,
};
const owed = {
  order_id: 'ord_1',
  from: '2027-02-05',
  total: 12_000,
  currency: 'USD',
  next_try_at: '2027-02-06T15:00:00Z',
  failure: 'declined',
};
const home = {
  '/api/v1/me': ana,
  '/api/v1/me/memberships': { items: [membership] },
  '/api/v1/me/passes': { items: [] },
  '/api/v1/payment-methods': {
    items: [card, { ...card, card_id: 'pmt_2', last4: '1881', is_in_use: false }],
  },
  '/api/v1/studios': { items: [{ studio_id: 'stu_1', name: 'Harbour' }] },
};

const section = async (name: string) => within(await screen.findByRole('region', { name }));

it('shows what someone is a member of, and lets them leave', async () => {
  const sent = open('/account', { ...home, '/api/v1/me/memberships/end': {} });
  const memberships = await section('Memberships');
  expect(
    memberships.getByText('Active · Next bill on February 5, 2027 · Paid with Visa •••• 4242'),
  ).toBeTruthy();
  await press('Leave: Every day');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ membership_id: 'mbs_1' });
  });
});

it('says why a bill is not paid, and goes to where one pays', async () => {
  const leave = vi.fn();
  const answers = {
    ...home,
    '/api/v1/me/memberships': {
      items: [{ ...membership, state: 'past_due', owed: [owed] }],
    },
    '/api/v1/me/memberships/pay': {},
  };
  open('/account', answers, { leave });
  const said = await screen.findByRole('alert');
  expect(said.textContent).toContain(
    '$120.00 is not paid yet, for the time from February 5, 2027.',
  );
  expect(said.textContent).toContain('Your bank said no to the card. We try the card again on');
  await press('Pay it now');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
});

it('asks for no money while the studio looks at a bill', async () => {
  const held = { ...membership, is_on_hold: true, owed: [{ ...owed, next_try_at: null }] };
  open('/account', { ...home, '/api/v1/me/memberships': { items: [held] } });
  const memberships = await section('Memberships');
  expect(memberships.getByText(/The studio is looking at it/)).toBeTruthy();
  expect(memberships.queryByText(/Next bill on/)).toBeNull();
  expect(memberships.queryByRole('button', { name: 'Pay it now' })).toBeNull();
});

it('leaves the bills of a child to who pays them', async () => {
  const child = { ...membership, payer_id: 'per_2', card: null };
  open('/account', { ...home, '/api/v1/me/memberships': { items: [child] } });
  const memberships = await section('Memberships');
  expect(memberships.getByText('Active')).toBeTruthy();
  expect(memberships.queryByRole('button')).toBeNull();
});

it('lets someone stay after all', async () => {
  const ending = { ...membership, state: 'ending', end_on: '2027-02-05' };
  const sent = open('/account', {
    ...home,
    '/api/v1/me/memberships': { items: [ending] },
    '/api/v1/me/memberships/keep': {},
  });
  expect(await screen.findByText('Ends soon · Until February 5, 2027')).toBeTruthy();
  await press('Stay after all');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/me/memberships/keep');
  });
});

it('chooses, removes and adds cards', async () => {
  const leave = vi.fn();
  const answers = {
    ...home,
    '/api/v1/payment-methods/use': {},
    '/api/v1/payment-methods/remove': {},
  };
  const sent = open('/account', answers, { leave });
  const cards = await section('Saved cards');
  expect(await cards.findByText('Ends 2029-04 · Memberships are charged to this one')).toBeTruthy();
  await press('Use for memberships: Visa •••• 1881');
  // Money may be taken at once, so it says so first.
  expect(await screen.findByText(/not paid yet is charged to it at once/)).toBeTruthy();
  expect(sent).toHaveLength(0);
  await press('Use for memberships');
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  await press('Remove Visa •••• 4242');
  expect(await screen.findByText(/If you have another card here/)).toBeTruthy();
  await press('Remove');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([{ card_id: 'pmt_2' }, { card_id: 'pmt_1' }]);
  });
  await press('Save another card');
  expect(leave).toHaveBeenCalledWith('/pay/card/stu_1');
});

it('shows the passes that can still be used', async () => {
  const pass = {
    pass_id: 'pas_1',
    name: { en: 'Five visits' },
    state: 'active',
    left: 3,
  };
  const items = [
    { ...pass, until: '2027-03-01' },
    {
      ...pass,
      pass_id: 'pas_2',
      name: { en: 'Every day' },
      state: 'paused',
      left: null,
    },
    { ...pass, pass_id: 'pas_3', name: { en: 'Old one' }, state: 'expired' },
  ];
  open('/account', { ...home, '/api/v1/me/passes': { items } });
  const passes = await section('What you can use');
  expect(passes.getByText('3 visits left · until March 1, 2027')).toBeTruthy();
  expect(passes.getByText('As many visits as you like · On hold')).toBeTruthy();
  expect(passes.queryByText('Old one')).toBeNull();
});

it('shows the bill of a private session, with a way to pay it', async () => {
  const leave = vi.fn();
  const bill: Schemas['OrderInfo'] = {
    order_id: 'ord_7',
    at_desk: false,
    number: 7,
    studio_id: 'stu_1',
    time_zone: 'America/New_York',
    state: 'awaiting_payment',
    buyer_id: 'per_1',
    buyer_name: 'Ana Ruiz',
    currency: 'USD',
    subtotal: cents(9_000),
    discount: cents(0),
    tax: cents(0),
    tip: cents(0),
    tip_refunded: cents(0),
    total: cents(9_000),
    created_at: '2027-01-09T14:00:00Z',
    paid_at: null,
    session_at: '2027-01-08T14:00:00Z',
    pay_by: '2027-01-23',
    lines: [
      {
        order_line_id: 'l1',
        product_id: 'prd_1',
        name: { en: 'One hour' },
        gives: { type: 'pass' },
        for_person_id: null,
        quantity: 1,
        unit: cents(9_000),
        discount: cents(0),
        tax: cents(0),
        total: cents(9_000),
        refunded: cents(0),
      },
    ],
    payments: [],
    still_booked: 0,
    refunds: [],
  };
  const answers = {
    ...home,
    '/api/v1/me/bills': { items: [{ order: bill, by_card: true }] },
    '/api/v1/me/memberships/pay': {},
  };
  const sent = open('/account', answers, { leave });
  const bills = await section('What you still have to pay');
  expect(bills.getByText(/^One hour · \$90\.00/)).toBeTruthy();
  expect(
    bills.getByText(/^Your session on .*Jan.* 8.* · to be paid by January 23, 2027$/),
  ).toBeTruthy();
  await press('Pay it now');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_7');
  });
  expect(sent.at(-1)?.input).toEqual({ order_id: 'ord_7' });
  cleanup();

  // Where no cards are taken, there is nothing to press.
  const atStudio = { ...answers, '/api/v1/me/bills': { items: [{ order: bill, by_card: false }] } };
  open('/account', atStudio);
  expect(await screen.findByText(/· you can pay it at the studio$/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Pay it now' })).toBeNull();
});
