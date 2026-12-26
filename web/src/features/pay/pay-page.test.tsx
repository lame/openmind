// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { CardForm, CardFormAsk } from '../../platform/platform.ts';
import { alertText, ana, open, press } from '../../testing/screen.tsx';
import { stageOf } from './pay-page.tsx';

afterEach(cleanup);

const order = {
  order_id: 'ord_1',
  number: 7,
  currency: 'USD',
  lines: [
    {
      order_line_id: 'l1',
      name: { en: 'Five visits' },
      quantity: 1,
      total: 9_000,
    },
  ],
  tax: 630,
  total: 9_630,
  refunds: [],
};
const form = {
  state: 'needs_client',
  public_key: 'pk_test_1',
  client_secret: 'secret_1',
  declined: false,
  keeps_card: false,
};
const buying = {
  '/api/v1/me': ana,
  '/api/v1/me/orders': { items: [order] },
  '/api/v1/checkout/card-form': form,
  '/api/v1/checkout/check': {
    order,
    payment: { payment_id: 'pay_1', state: 'needs_client' },
  },
};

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
  const { asked, cardForm } = stripe('Your card has expired.', null);
  const answers = { ...buying, '/api/v1/checkout/card-form': [form, form] };
  const sent = open('/pay/ord_1', answers, { cardForm });
  expect(await screen.findByText('Five visits')).toBeTruthy();
  await press('Pay $96.30');
  expect(await alertText()).toBe('Your card has expired.');
  expect(screen.queryByText(/We keep this card/)).toBeNull();
  const opened = sent.length;
  await press('Pay $96.30');
  expect(await screen.findByText(/Your bank is working on it/)).toBeTruthy();
  // A test puts each screen up twice, and the first form is closed again.
  expect(asked.at(-1)).toEqual({
    publicKey: 'pk_test_1',
    clientSecret: 'secret_1',
    goal: 'pay',
    language: 'en',
    back: 'https://studio.example/pay/ord_1',
  });
  expect(new Set(asked.map(({ clientSecret }) => clientSecret)).size).toBe(1);
  // Asked when the page opened, and again after the form was sent.
  await waitFor(() => {
    expect(sent.length).toBeGreaterThan(opened);
  });
});

it('says beforehand that the card is kept', async () => {
  const keeps = { ...form, keeps_card: true, declined: true };
  const answers = { ...buying, '/api/v1/checkout/card-form': keeps };
  open('/pay/ord_1', answers, { cardForm: stripe().cardForm });
  expect(await screen.findByText(/all memberships that you pay for here/)).toBeTruthy();
  expect(await alertText()).toContain('Your bank said no to the last card');
});

it('says that it is paid, or that the money goes back', async () => {
  const paid = { ...form, state: 'succeeded', client_secret: null };
  open('/pay/ord_1', { ...buying, '/api/v1/checkout/card-form': paid });
  expect(await screen.findByText('It is paid. Thank you!')).toBeTruthy();
  cleanup();
  const failed = { ...form, state: 'failed', client_secret: null };
  const back = { payment_id: 'pay_1', state: 'failed', failure: 'sent_back' };
  open('/pay/ord_1', {
    ...buying,
    '/api/v1/checkout/card-form': failed,
    '/api/v1/checkout/check': { order, payment: back },
  });
  expect(await screen.findByText(/on its way back to you/)).toBeTruthy();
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
  const open = { state: 'needs_client', client_secret: 's' } as const;
  expect(stageOf(open, false)).toBe('fill_in');
  expect(stageOf(open, true)).toBe('working');
  expect(stageOf({ state: 'starting', client_secret: null }, false)).toBe('preparing');
  expect(stageOf({ state: 'cancelling', client_secret: null }, false)).toBe('closing');
  expect(stageOf({ state: 'cancelled', client_secret: null }, false)).toBe('over');
});

it('saves a card without paying', async () => {
  const { asked, cardForm } = stripe();
  // Every answer is another form. The first one stays.
  const forms = ['s1', 's2'].map((one) => ({
    public_key: 'pk_test_1',
    client_secret: one,
  }));
  const sent = open(
    '/pay/card/stu_1',
    {
      '/api/v1/me': ana,
      '/api/v1/payment-methods/form': forms,
      '/api/v1/payment-methods/check': { items: [] },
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

it('looks for the card when a bank sent the person back', async () => {
  const sent = open('/pay/card/stu_1?setup_intent=seti_1&redirect_status=succeeded', {
    '/api/v1/me': ana,
    '/api/v1/payment-methods/check': { items: [] },
  });
  expect(await screen.findByText('The card is saved.')).toBeTruthy();
  expect(sent[0]?.path).toBe('/api/v1/payment-methods/check');
});
