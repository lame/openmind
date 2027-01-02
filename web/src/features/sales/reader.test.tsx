// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay } from '../../testing/harbour-week.ts';
import { ana, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const order = {
  order_id: 'ord_1',
  at_desk: true,
  number: 7,
  studio_id: 'stu_1',
  time_zone: 'America/New_York',
  state: 'open',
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
  paid_at: null,
  lines: [],
  payments: [],
  still_booked: 0,
  refunds: [],
};
const waiting = { ...order, state: 'awaiting_payment' };
const paid = { ...order, state: 'paid', paid_at: '2027-01-05T14:01:00Z' };
const card = (state: string, failure: string | null = null) => ({
  payment_id: 'pay_1',
  reader_name: 'Front desk',
  state,
  is_open: ['starting', 'needs_client', 'cancelling'].includes(state),
  failure,
});
const asks = { order: waiting, payment: card('needs_client') };
const over = (failure: string) => ({ order: waiting, payment: card('cancelled', failure) });

const SEND = '/api/v1/desk/reader/pay';
const CHECK = '/api/v1/desk/reader/check';
const STOP = '/api/v1/desk/reader/stop';
const front = { reader_id: 'rdr_1', name: 'Front desk' };
const seller: Schemas['Me'] = { ...ana, permissions: [{ permission: 'sales.create' }] };
const desk = {
  '/api/v1/me': seller,
  '/api/v1/places': { items: [bay] },
  '/api/v1/desk/sale': order,
  '/api/v1/desk/readers': { items: [front] },
  [SEND]: asks,
};
const inputs = (sent: readonly { path: string; input: unknown }[], path: string) =>
  sent.filter((one) => one.path === path).map(({ input }) => input);

it('asks for a card at the reader until it is paid', async () => {
  const sent = open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/sale': [order, waiting, paid],
    [CHECK]: [asks, { order: paid, payment: card('succeeded') }],
  });
  await press('Ask for a card, $50.00');
  expect(await screen.findByText(/Front desk asks for a card for \$50\.00/)).toBeTruthy();
  // Nothing else can be pressed meanwhile, so it is not paid twice.
  expect(screen.queryByText('To pay: $50.00. How did they pay?')).toBeNull();
  expect(await screen.findByText(/^Paid/)).toBeTruthy();
  expect(inputs(sent, SEND)).toEqual([{ order_id: 'ord_1', reader_id: 'rdr_1' }]);
});

it('says why no card was taken, and offers every way again', async () => {
  open('/sales/ord_1', { ...desk, '/api/v1/desk/sale': waiting, [CHECK]: over('reader_off') });
  expect(await screen.findByText(/The reader is off/)).toBeTruthy();
  expect(await screen.findByText('Ask for a card, $50.00')).toBeTruthy();
  expect(screen.getByText('To pay: $50.00. How did they pay?')).toBeTruthy();
  expect(screen.getByText('Call it off')).toBeTruthy();
});

it('stops the reader', async () => {
  const sent = open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/sale': waiting,
    [CHECK]: [asks, over('given_up')],
    [STOP]: { order: waiting, payment: card('cancelling') },
  });
  await press('Stop asking for a card');
  expect(await screen.findByText(/stopped before a card was taken/)).toBeTruthy();
  expect(inputs(sent, STOP)).toEqual([{ order_id: 'ord_1' }]);
});

it('goes on asking when an answer does not come', async () => {
  open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/sale': waiting,
    [CHECK]: [asks, refused('service_unavailable'), over('declined')],
  });
  expect(await screen.findByText(/asks for a card for/)).toBeTruthy();
  expect(await screen.findByText('The card was declined.')).toBeTruthy();
});

it('offers no other way to pay before it knows what the reader did', async () => {
  const sent = open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/sale': waiting,
    [CHECK]: [refused('service_unavailable'), over('declined')],
  });
  await waitFor(() => {
    expect(sent.some(({ path }) => path === CHECK)).toBe(true);
  });
  await new Promise((resolve) => setTimeout(resolve, 100));
  expect(screen.getByText(/we ask what became of the card/)).toBeTruthy();
  expect(screen.queryByText('To pay: $50.00. How did they pay?')).toBeNull();
  expect(await screen.findByText('The card was declined.')).toBeTruthy();
  expect(await screen.findByText('To pay: $50.00. How did they pay?')).toBeTruthy();
});

it('can be stopped only while that is possible', async () => {
  open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/sale': waiting,
    [CHECK]: { order: waiting, payment: { ...card('processing'), is_open: true } },
  });
  expect(await screen.findByText(/we ask what became of the card/)).toBeTruthy();
  expect(screen.queryByText('Stop asking for a card')).toBeNull();
});

it('lets the desk choose among several readers, and shows none where there is none', async () => {
  const back = { reader_id: 'rdr_2', name: 'Back room' };
  const sent = open('/sales/ord_1', {
    ...desk,
    '/api/v1/desk/readers': { items: [front, back] },
    [CHECK]: asks,
  });
  fireEvent.change(await screen.findByLabelText('Which reader'), { target: { value: 'rdr_2' } });
  await press('Ask for a card, $50.00');
  await waitFor(() => {
    expect(inputs(sent, SEND)).toEqual([{ order_id: 'ord_1', reader_id: 'rdr_2' }]);
  });
  cleanup();
  open('/sales/ord_1', { ...desk, '/api/v1/desk/readers': { items: [] } });
  expect(await screen.findByText('To pay: $50.00. How did they pay?')).toBeTruthy();
  expect(screen.queryByText(/Ask for a card/)).toBeNull();
});
