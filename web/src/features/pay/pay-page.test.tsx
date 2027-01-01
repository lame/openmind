// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { CardForm, CardFormAsk } from '../../platform/platform.ts';
import { alertText, ana, keeper, open, press } from '../../testing/screen.tsx';
import { stageOf } from './pay-page.tsx';

afterEach(cleanup);

const line = {
  order_line_id: 'l1',
  name: { en: 'Five visits' },
  gives: { type: 'pass' },
  quantity: 1,
  unit: 9_000,
  discount: 0,
  tax: 630,
  total: 9_630,
};
const order = {
  order_id: 'ord_1',
  number: 7,
  currency: 'USD',
  lines: [line],
  subtotal: 9_000,
  discount: 0,
  tip: 0,
  tax: 630,
  total: 9_630,
};
const form = {
  order,
  is_bill: false,
  state: 'needs_client',
  failure: null,
  public_key: 'pk_test_1',
  client_secret: 'secret_1',
  declined: false,
  keeps_card: false,
  pays_at: 'here',
  by_card: 9_630,
  is_try_out: false,
};
const FORM = '/api/v1/checkout/card-form';
const CHECK = '/api/v1/checkout/check';
const buying = { '/api/v1/me': ana, [FORM]: form, [CHECK]: { order } };
const checks = (sent: readonly { path: string }[]) => sent.filter(({ path }) => path === CHECK);
const shown = async () => (await screen.findAllByRole('listitem')).map((one) => one.textContent);

/** A form of Stripe that says these things, one after the other. */
function stripe(...says: (string | null)[]) {
  const asked: Omit<CardFormAsk, 'place'>[] = [];
  const close = vi.fn();
  const cardForm = ({ place, ...facts }: CardFormAsk): Promise<CardForm> => {
    place.textContent = 'The form of Stripe';
    asked.push(facts);
    return Promise.resolve({
      send: () => Promise.resolve(says.shift() ?? null),
      close,
    });
  };
  return { asked, close, cardForm };
}

it('pays in the form of Stripe', async () => {
  const { asked, cardForm } = stripe(null);
  const sent = open('/pay/ord_1', buying, { cardForm });
  expect(await shown()).toEqual(['Five visits · $90.00', 'Tax · $6.30', 'Total · $96.30']);
  expect(screen.queryByText(/We keep this card/)).toBeNull();
  await press('Pay $96.30');
  expect(await screen.findByText(/Your bank is working on it/)).toBeTruthy();
  // A test puts each screen up twice, and the first form is closed again.
  expect(asked.at(-1)).toEqual({
    publicKey: 'pk_test_1',
    clientSecret: 'secret_1',
    goal: 'pay',
    language: 'en',
    back: 'https://studio.example/pay/ord_1',
    isTryOut: false,
  });
  expect(new Set(asked.map(({ clientSecret }) => clientSecret)).size).toBe(1);
  expect(checks(sent).length).toBeGreaterThan(1);
});

it('asks the server also when Stripe says that it went wrong', async () => {
  const { cardForm } = stripe('Your card has expired.', '');
  // What is in the list at the time is what the server says.
  const says = [form];
  const answers = { ...buying, [FORM]: says };
  const kept = keeper();
  kept.put('discount', 'SUMMER-10');
  const sent = open('/pay/ord_1', answers, { cardForm, kept });
  await press('Pay $96.30');
  expect(await alertText()).toBe('Your card has expired.');
  const before = checks(sent).length;
  // The connection is lost after the money was taken.
  says[0] = { ...form, state: 'succeeded' };
  await press('Pay $96.30');
  expect(await screen.findByText('It is paid. Thank you!')).toBeTruthy();
  // The code of a link was for this.
  expect(kept.take('discount')).toBeNull();
  expect(checks(sent).length).toBeGreaterThan(before);
});

it('keeps what was typed when Stripe does not answer once', async () => {
  const { close, cardForm } = stripe('Try again.');
  const says: object[] = [form];
  const answers = { ...buying, [FORM]: says };
  open('/pay/ord_1', answers, { cardForm });
  await screen.findByRole('button', { name: 'Pay $96.30' });
  const closed = close.mock.calls.length;
  says[0] = { ...form, client_secret: null, declined: true };
  await press('Pay $96.30');
  // It was read again, and the form is still the same.
  expect(await screen.findByText(/Your bank said no to the last card/)).toBeTruthy();
  expect(screen.getByText('Try again.')).toBeTruthy();
  expect(screen.getByText('The form of Stripe')).toBeTruthy();
  expect(close.mock.calls.length).toBe(closed);
});

it('says that the desk takes the card', async () => {
  const atDesk = { ...form, client_secret: null, pays_at: 'desk' };
  open('/pay/ord_1', { ...buying, [FORM]: atDesk });
  expect(await screen.findByText(/This is being paid at the desk now/)).toBeTruthy();
});

it('tells joining from the membership, and tax that is in the price', async () => {
  const month = { ...line, name: { en: 'Every day' }, gives: { type: 'membership' } };
  const fee = { ...month, order_line_id: 'l2', gives: { type: 'sign_up_fee' }, unit: 2_000 };
  const both = { ...order, lines: [month, fee], subtotal: 11_000, tax: 720, total: 11_000 };
  open('/pay/ord_1', { ...buying, [FORM]: { ...form, order: both } });
  expect(await shown()).toEqual([
    'Every day · $90.00',
    'Joining Every day, once · $20.00',
    'Total · $110.00with $7.20 tax in it',
  ]);
});

it('says beforehand that the card is kept', async () => {
  const keeps = { ...form, keeps_card: true, declined: true };
  const answers = { ...buying, [FORM]: keeps };
  open('/pay/ord_1', answers, { cardForm: stripe().cardForm });
  expect(await screen.findByText(/all memberships that you pay for here/)).toBeTruthy();
  expect(await alertText()).toContain('Your bank said no to the last card');
});

it.each([
  [{ state: 'succeeded' }, 'It is paid. Thank you!', 'See what you have'],
  [
    { state: 'succeeded', order: { ...order, total: 0 }, public_key: null },
    'It is yours, and costs nothing.',
    'See what you have',
  ],
  [{ state: 'failed', failure: 'sent_back' }, /on its way back to you/, 'Back to the prices'],
  [{ state: 'cancelled' }, 'This was not paid, and is over.', 'Back to the prices'],
  [{ state: 'cancelled', is_bill: true }, /the bill is still open/, 'See what you have'],
])('says what became of it: %o', async (facts, said, link) => {
  open('/pay/ord_1', { ...buying, [FORM]: { ...form, client_secret: null, ...facts } });
  expect(await screen.findByText(said)).toBeTruthy();
  expect(screen.getByRole('link', { name: link })).toBeTruthy();
});

const place = {
  booking_id: 'bkg_1',
  session_id: 'ses_1',
  state: 'held',
  for_this_alone: false,
  kept_until: null,
};

it.each([
  ['held', '2999-01-01T00:00:00Z', /We keep your place until/],
  ['held', '2020-01-01T00:00:00Z', /not kept any more/],
  ['cancelled', null, /not kept any more/],
  ['booked', null, 'Your place is booked.'],
])('says how long the place is kept: %s', async (state, kept_until, said) => {
  const kept = { ...form, place: { ...place, state, kept_until } };
  open('/pay/ord_1', { ...buying, [FORM]: kept }, { cardForm: stripe().cardForm });
  expect(await screen.findByText(said)).toBeTruthy();
});

it('says that late money for one private session goes back', async () => {
  const kept = { ...form, place: { ...place, for_this_alone: true } };
  open('/pay/ord_1', { ...buying, [FORM]: kept }, { cardForm: stripe().cardForm });
  expect(await screen.findByText(/If not, your money goes back to you/)).toBeTruthy();
});

it.each([
  ['succeeded', 'booked', 'Your place is booked.'],
  ['succeeded', 'waitlisted', /first in line/],
  ['succeeded', 'cancelled', /Your place is not booked/],
  ['succeeded', 'offered', /Take it in your bookings/],
  ['cancelled', 'held', 'This was not paid, and is over.'],
  ['cancelled', 'booked', 'Your place is booked.'],
])('says what became of the place: %s, %s', async (state, booking, said) => {
  const ended = { ...form, client_secret: null, state, place: { ...place, state: booking } };
  open('/pay/ord_1', { ...buying, [FORM]: ended });
  expect(await screen.findByText(said)).toBeTruthy();
  expect(screen.getByRole('link', { name: 'My bookings' })).toBeTruthy();
});

it('says so when the form cannot be shown', async () => {
  open('/pay/ord_1', buying);
  expect(await alertText()).toContain('could not be shown');
  expect(screen.queryByRole('button', { name: /^Pay/ })).toBeNull();
});

it('gives up buying', async () => {
  const { cardForm } = stripe();
  const sent = open('/pay/ord_1', { ...buying, '/api/v1/checkout/leave': {} }, { cardForm });
  await press('Do not pay');
  await waitFor(() => {
    expect(sent.map(({ path }) => path)).toContain('/api/v1/checkout/leave');
  });
});

it('waits for a form that is still being made', () => {
  const stage = (state: Parameters<typeof stageOf>[0], hasForm = false, isTaken = false) =>
    stageOf(state, { hasForm, isTaken });
  expect(stage('needs_client', true)).toBe('fill_in');
  expect(stage('needs_client', true, true)).toBe('working');
  expect(stage('starting')).toBe('preparing');
  expect(stage('cancelling')).toBe('closing');
  expect(stage('cancelled')).toBe('over');
});

it('saves a card without paying', async () => {
  const { asked, cardForm } = stripe();
  // Every answer is another form. The first one stays.
  const forms = ['s1', 's2'].map((one) => ({
    public_key: 'pk_test_1',
    client_secret: one,
    is_try_out: false,
  }));
  const sent = open(
    '/pay/card/stu_1',
    {
      '/api/v1/me': ana,
      '/api/v1/payment-methods/form': forms,
      '/api/v1/payment-methods/check': { items: [{}] },
    },
    { cardForm },
  );
  expect(await screen.findByText(/We keep this card/)).toBeTruthy();
  await press('Save the card');
  expect(await screen.findByText('The card is saved.')).toBeTruthy();
  const facts = asked.map(({ goal, clientSecret }) => `${goal} ${clientSecret}`);
  expect(new Set(facts)).toEqual(new Set(['save s1']));
  expect(sent.at(-1)?.input).toEqual({ studio_id: 'stu_1' });
});

it.each([
  ['succeeded', { items: [{}] }, 'The card is saved.'],
  ['succeeded', { items: [] }, 'The card is not there yet.'],
  ['failed', { items: [{}] }, /so the card was not saved/],
])('believes only the server that a card is saved: %s', async (status, found, said) => {
  open(`/pay/card/stu_1?setup_intent=seti_1&redirect_status=${status}`, {
    '/api/v1/me': ana,
    '/api/v1/payment-methods/check': found,
    '/api/v1/payment-methods/form': {
      public_key: 'pk_test_1',
      client_secret: 's1',
      is_try_out: false,
    },
  });
  expect(await screen.findByText(said)).toBeTruthy();
});

it('looks again for a card that was not there', async () => {
  open('/pay/card/stu_1?setup_intent=seti_1&redirect_status=succeeded', {
    '/api/v1/me': ana,
    '/api/v1/payment-methods/check': [{ items: [] }, { items: [] }, { items: [{}] }],
  });
  expect(await screen.findByText('The card is not there yet.')).toBeTruthy();
  await press('Try again');
  expect(await screen.findByText('The card is saved.')).toBeTruthy();
});

it('tells the card form that this is a try-out', async () => {
  const { asked, cardForm } = stripe();
  open('/pay/ord_1', { ...buying, [FORM]: { ...form, is_try_out: true } }, { cardForm });
  await screen.findByRole('button', { name: 'Pay $96.30' });
  expect(new Set(asked.map(({ isTryOut }) => isTryOut))).toEqual(new Set([true]));
});

it('tells the saved card form that this is a try-out', async () => {
  const { asked, cardForm } = stripe();
  open(
    '/pay/card/stu_1',
    {
      '/api/v1/me': ana,
      '/api/v1/payment-methods/form': {
        public_key: 'pk_test_1',
        client_secret: 's1',
        is_try_out: true,
      },
      '/api/v1/payment-methods/check': { items: [{}] },
    },
    { cardForm },
  );
  await screen.findByRole('button', { name: 'Save the card' });
  expect(new Set(asked.map(({ isTryOut }) => isTryOut))).toEqual(new Set([true]));
});

it('says what credit pays, and asks the card for the rest', async () => {
  const { cardForm } = stripe();
  open('/pay/ord_1', { ...buying, [FORM]: { ...form, by_card: 5_630 } }, { cardForm });
  expect(await screen.findByRole('button', { name: 'Pay $56.30' })).toBeTruthy();
  expect(screen.getByText(/\$40.00 of it comes from your credit/)).toBeTruthy();
});

it('says while it waits for the form that cards do not work, and shows the form later', async () => {
  const { cardForm } = stripe();
  const early = { ...form, state: 'starting', client_secret: null };
  const cards = { items: [{ what: 'cards', since: '2027-01-05T15:00:00Z' }] };
  const answers = { ...buying, [FORM]: [early, early, form], '/api/v1/outages': cards };
  open('/pay/ord_1', answers, { cardForm });
  const line = await screen.findByText(/^Paying by card does not work/);
  expect(line.textContent).toContain('Nothing was taken');
  expect(await screen.findByRole('button', { name: 'Pay $96.30' })).toBeTruthy();
  expect(screen.queryByText(/^Paying by card does not work/)).toBeNull();
});
