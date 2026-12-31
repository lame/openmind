// @vitest-environment happy-dom
import { act, cleanup, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../api/client.ts';
import type { BoxFormAsk, BoxStripe, Typed } from '../platform/box-form.ts';
import { alertText, press, refused, type } from '../testing/screen.tsx';
import { BoxApp } from './app.tsx';
import type { FromBox } from './messages.ts';
import { openEar } from './page-around.ts';

const WEBSITE = 'https://www.example.com';
const SHOW = '/api/v1/checkout/box/show';
const PAY = '/api/v1/checkout/box/pay';
const GO_ON = '/api/v1/checkout/box/go-on';

const shown: Schemas['BoxShown'] = {
  order: {
    order_id: 'ord_1',
    number: 7,
    currency: 'USD',
    lines: [
      {
        order_line_id: 'l1',
        product_id: 'prd_1',
        refunded: 0,
        name: { en: 'Five visits' },
        gives: { type: 'pass' },
        quantity: 1,
        unit: 9_000,
        discount: 0,
        tax: 630,
        total: 9_630,
      },
    ],
    subtotal: 9_000,
    discount: 0,
    tip: 0,
    tax: 630,
    total: 9_630,
    state: 'awaiting_payment',
    at_desk: false,
    created_at: '2027-01-05T14:00:00Z',
    payments: [],
    studio_id: 'stu_1',
    time_zone: 'America/New_York',
    tip_refunded: 0,
    refunds: [],
  },
  studio: 'Harbour Yoga',
  page: WEBSITE,
  buyer: { name: 'Bea', email: 'b•••@example.com' },
  by_card: 9_630,
  keeps_card: false,
  repeats: null,
  has_saved_card: false,
  is_try_out: false,
  is_bill: false,
  public_key: 'pk_test_1',
  now: { type: 'ready' },
  ends_at: null,
};
const at = (now: Schemas['BoxNow']) => ({ ...shown, now });

// The page around the box. In the tests, both are in the same window.
const around = {
  postMessage: vi.fn<(message: FromBox, origin: string) => void>(),
};
beforeEach(() => {
  Object.defineProperty(window, 'parent', {
    configurable: true,
    value: around,
  });
});
afterEach(() => {
  cleanup();
  around.postMessage.mockReset();
  document.documentElement.removeAttribute('style');
});

const says = (
  data: unknown,
  { origin = WEBSITE, source = around }: { origin?: string; source?: unknown } = {},
) => {
  act(() => {
    const event = new MessageEvent('message', { data, origin });
    Object.defineProperty(event, 'source', { value: source });
    window.dispatchEvent(event);
  });
};
const hello = { v: 1, type: 'hello' };
const told = () =>
  around.postMessage.mock.calls.map(([message]) => message).filter(({ type }) => type !== 'height');

function stripe(typed: Typed = { token: 'ctoken_1' }, canShowBank = true) {
  const asked: BoxFormAsk[] = [];
  const drawn = vi.fn();
  const bankCheck = vi.fn(() => Promise.resolve(canShowBank));
  const made: BoxStripe = {
    form: (ask) => {
      asked.push(ask);
      ask.place.textContent = 'The form of Stripe';
      return Promise.resolve({
        read: () => Promise.resolve(typed),
        draw: drawn,
        close: () => undefined,
      });
    },
    bankCheck,
  };
  return {
    asked,
    drawn,
    bankCheck,
    stripe: () => Promise.resolve<BoxStripe | null>(made),
  };
}

/** What the server says to a path, one answer after another. The last one stays. */
function open(answers: Record<string, unknown[]>, opened = stripe().stripe) {
  const sent: { path: string; ticket: string | null; input: unknown; secret?: string }[] = [];
  const send: typeof fetch = (path, request) => {
    const at = typeof path === 'string' ? path : '';
    const headers = new Headers(request?.headers);
    const ticket = headers.get('Authorization');
    const secret = headers.get('Openmind-Card-Secret');
    const input: unknown = typeof request?.body === 'string' ? JSON.parse(request.body) : null;
    sent.push({ path: at, ticket, input, ...(secret !== null && { secret }) });
    const waiting = answers[at] ?? [];
    const answer = waiting.length > 1 ? waiting.shift() : waiting[0];
    return Promise.resolve(answer instanceof Response ? answer.clone() : Response.json(answer));
  };
  render(
    <BoxApp
      window={window}
      hear={openEar(window)}
      send={send}
      ticket="tkt"
      language="en"
      stripe={opened}
      now={() => new Date('2027-01-05T14:30:00Z')}
    />,
  );
  return sent;
}

it('shows nothing and asks nothing before the page says hello', () => {
  const sent = open({ [SHOW]: [shown] });
  says({ v: 1, type: 'language', language: 'es' });
  says(hello, { source: window });
  expect(sent).toEqual([]);
  expect(document.querySelector('main')).toBeNull();
});

it('hears a hello that came before it was drawn', () => {
  const ear = openEar(window);
  const heard: unknown[] = [];
  says(hello);
  ear(({ data }) => heard.push(data));
  says({ v: 1, type: 'language', language: 'es' });
  expect(heard).toEqual([hello, { v: 1, type: 'language', language: 'es' }]);
});

it('shows nothing on a page that is not the one of the order', async () => {
  const sent = open({ [SHOW]: [shown] });
  says(hello, { origin: 'https://elsewhere.example' });
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  await Promise.resolve();
  expect(document.querySelector('main')?.textContent).toBe('');
  expect(told()).toEqual([]);
});

it('takes a card, and tells the page to look, never that it is paid', async () => {
  const card = stripe();
  const sent = open(
    { [SHOW]: [shown, at({ type: 'paid' })], [PAY]: [{ type: 'paid' }] },
    card.stripe,
  );
  says(hello);
  expect(await screen.findByText('For Bea, b•••@example.com')).toBeTruthy();
  await press('Pay $96.30');
  expect(await screen.findByText(/^It is paid/)).toBeTruthy();
  expect(card.asked).toMatchObject([{ amount: 9_630, currency: 'USD', keepsCard: false }]);
  expect(sent.find(({ path }) => path === PAY)).toEqual({
    path: PAY,
    ticket: 'Ticket tkt',
    input: { with: { type: 'new_card', confirmation_token: 'ctoken_1', email: null } },
  });
  expect(told()).toEqual([
    { v: 1, type: 'ready' },
    { v: 1, type: 'busy', busy: true },
    { v: 1, type: 'busy', busy: false },
    { v: 1, type: 'look_now' },
  ]);
  expect(around.postMessage.mock.calls.every(([, origin]) => origin === WEBSITE)).toBe(true);
});

it('says in a try-out studio, and only there, that nothing is real', async () => {
  open({ [SHOW]: [{ ...shown, is_try_out: true }] });
  says(hello);
  expect(await screen.findByText('Try-out')).toBeTruthy();
  cleanup();
  open({ [SHOW]: [shown] });
  says(hello);
  expect(await screen.findByText('Harbour Yoga')).toBeTruthy();
  expect(screen.queryByText('Try-out')).toBeNull();
});

it('says each time that the bank said no', async () => {
  const no = at({ type: 'declined', try_again: true });
  open({ [SHOW]: [shown, no], [PAY]: [{ type: 'declined', try_again: true }] });
  says(hello);
  const declined = () => told().filter(({ type }) => type === 'declined').length;
  await press('Pay $96.30');
  expect(await alertText()).toContain('was not charged');
  await waitFor(() => {
    expect(declined()).toBe(1);
  });
  await press('Pay $96.30');
  await waitFor(() => {
    expect(declined()).toBe(2);
  });
});

it('ends when the bank said no too often, and when the time is over', async () => {
  open({ [SHOW]: [at({ type: 'declined', try_again: false })] });
  says(hello);
  expect(await alertText()).toContain('this order is over');
  expect(screen.queryByRole('button')).toBeNull();
  cleanup();
  open({ [SHOW]: [at({ type: 'over' })] });
  says(hello);
  expect(await alertText()).toContain('time to pay is over');
  expect(told()).toContainEqual({ v: 1, type: 'over' });
});

it('never says that nothing was charged when it does not know', async () => {
  open({ [SHOW]: [refused('needs_sign_in')] });
  says(hello);
  expect(await alertText()).toContain('Look in your account before you pay again');
  expect(told()).toEqual([{ v: 1, type: 'look_now' }]);
});

it('keeps what became of it when someone comes back to the tab', async () => {
  const sent = open({
    [SHOW]: [at({ type: 'paid' }), refused('needs_sign_in')],
  });
  says(hello);
  await screen.findByText(/^It is paid/);
  act(() => {
    document.dispatchEvent(new Event('visibilitychange'));
    window.dispatchEvent(new Event('focus'));
  });
  await Promise.resolve();
  expect(sent.filter(({ path }) => path === SHOW)).toHaveLength(1);
});

it('leads on when the check of the bank can not be shown', async () => {
  const bank = at({ type: 'bank_check', client_secret: 'secret_1' });
  open({ [SHOW]: [bank] }, () => Promise.resolve(null));
  says(hello);
  expect(await screen.findByRole('link', { name: 'Pay on a page of its own' })).toBeTruthy();
});

it('asks for the email address before a card is kept', async () => {
  const sent = open({
    [SHOW]: [{ ...shown, keeps_card: true }],
    [PAY]: [refused('wrong_fields', [{ field: 'with.email', code: 'wrong_form' }])],
  });
  says(hello);
  await type('Your email address', 'bea@example.com');
  await press('Pay $96.30');
  await waitFor(() => {
    expect(sent.find(({ path }) => path === PAY)?.input).toMatchObject({
      with: { email: 'bea@example.com' },
    });
  });
});

const CODE = '/api/v1/checkout/box/saved-card/start';
const OPEN = '/api/v1/checkout/box/saved-card/open';
const CARDS = {
  secret: 'opened_1',
  cards: [
    { card_id: 'pm_1', brand: 'visa', last4: '4242', expires: '2029-04' },
    { card_id: 'pm_2', brand: 'mastercard', last4: '4444', expires: null },
  ],
};

it('pays with a saved card after a code by email', async () => {
  const show: unknown[] = [{ ...shown, has_saved_card: true }];
  const sent = open({
    [SHOW]: show,
    [CODE]: [{ minutes: 10 }],
    [OPEN]: [CARDS],
    [PAY]: [{ type: 'working' }],
  });
  says(hello);
  await press('Use a card you saved');
  // No form for a new card stands beside the code.
  expect(screen.queryByText('The form of Stripe')).toBeNull();
  expect(sent.map(({ path }) => path)).not.toContain(CODE);
  await press('Send the digits');
  expect((await screen.findByRole('status')).textContent).toContain('b•••@example.com');
  await type('The 8 digits from the email', '1234 5678');
  await press('Go on');
  (await screen.findByLabelText('Mastercard •••• 4444')).click();
  show.splice(0, 1, at({ type: 'paid' }));
  await press('Pay $96.30');
  expect(await screen.findByText(/^It is paid/)).toBeTruthy();
  expect(sent.find(({ path }) => path === OPEN)?.input).toEqual({ code: '1234 5678' });
  expect(sent.find(({ path }) => path === PAY)).toMatchObject({
    secret: 'opened_1',
    input: { with: { type: 'saved_card', card_id: 'pm_2' } },
  });
});

it('says that a code is wrong, and goes back to a new card', async () => {
  open({
    [SHOW]: [{ ...shown, has_saved_card: true }],
    [CODE]: [{ minutes: 10 }],
    [OPEN]: [refused('wrong_code')],
  });
  says(hello);
  await press('Use a card you saved');
  await press('Send the digits');
  await type('The 8 digits from the email', '00000000');
  await press('Go on');
  expect(await alertText()).not.toBe('');
  await press('Send new digits');
  expect(await screen.findByText(/^We sent new digits/)).toBeTruthy();
  // What was wrong with the ones before is gone, and the field is empty and ready.
  expect(screen.queryByRole('alert')).toBeNull();
  expect(document.activeElement?.getAttribute('name')).toBe('code');
  await press('Type a new card');
  expect(await screen.findByText('The form of Stripe')).toBeTruthy();
});

it('asks for a new code when the bank waits and the box was closed meanwhile', async () => {
  const card = stripe();
  const show: unknown[] = [at({ type: 'bank_check', client_secret: null })];
  const sent = open(
    {
      [SHOW]: show,
      [CODE]: [{ minutes: 10 }],
      [OPEN]: [CARDS],
      [GO_ON]: [{ type: 'paid' }],
    },
    card.stripe,
  );
  says(hello);
  await press('Send the digits');
  await type('The 8 digits from the email', '12345678');
  show.push(at({ type: 'bank_check', client_secret: 'secret_1' }), at({ type: 'paid' }));
  await press('Go on');
  expect(await screen.findByText(/^It is paid/)).toBeTruthy();
  expect(card.bankCheck).toHaveBeenCalledExactlyOnceWith('secret_1', expect.any(AbortSignal));
  expect(sent.find(({ path }) => path === GO_ON)?.secret).toBe('opened_1');
});

it('says what a membership takes later', async () => {
  const repeats = {
    price: 12_000,
    every: { type: 'months', count: 1 },
    next_on: '2027-02-05',
  } as const;
  open({ [SHOW]: [{ ...shown, repeats }] });
  says(hello);
  expect(
    await screen.findByText(
      'After that, $120.00 every month, from February 5, 2027, until you end it.',
    ),
  ).toBeTruthy();
});

it('does not pay with a card that is not filled in', async () => {
  const sent = open(
    { [SHOW]: [shown] },
    stripe({ wrong: 'Your card number is incomplete.' }).stripe,
  );
  says(hello);
  await press('Pay $96.30');
  expect(await alertText()).toBe('Your card number is incomplete.');
  expect(sent.map(({ path }) => path)).not.toContain(PAY);
});

it('goes on after the check of the bank', async () => {
  const card = stripe();
  const bank = at({ type: 'bank_check', client_secret: 'secret_1' });
  const sent = open(
    { [SHOW]: [bank, at({ type: 'paid' })], [GO_ON]: [{ type: 'paid' }] },
    card.stripe,
  );
  says(hello);
  expect(await screen.findByText(/^It is paid/)).toBeTruthy();
  expect(card.bankCheck).toHaveBeenCalledExactlyOnceWith('secret_1', expect.any(AbortSignal));
  expect(sent.map(({ path }) => path)).toContain(GO_ON);
});

it('offers a page of its own where the form can not be shown', async () => {
  open({ [SHOW]: [shown] }, () => Promise.resolve(null));
  says(hello);
  const link = await screen.findByRole('link', {
    name: 'Pay on a page of its own',
  });
  const url = `${window.location.origin}/pay/box#tkt`;
  expect(link.getAttribute('href')).toBe(url);
  expect(told()).toContainEqual({ v: 1, type: 'continue_outside', url });
});

it('works as a page of its own too', async () => {
  Object.defineProperty(window, 'parent', {
    configurable: true,
    value: window,
  });
  open({ [SHOW]: [shown] });
  expect(await screen.findByRole('button', { name: 'Pay $96.30' })).toBeTruthy();
});

it('takes the look and the language of the page', async () => {
  const card = stripe();
  open({ [SHOW]: [shown] }, card.stripe);
  says(hello);
  await screen.findByRole('button', { name: 'Pay $96.30' });
  const look = {
    text: '#222222',
    background: '#fff8f0',
    accent: '#7a4b8a',
    fontSize: 18,
    corner: 0,
    font: 'serif',
    labels: 'above',
  };
  says({ v: 1, type: 'look', look }, { origin: 'https://elsewhere.example' });
  expect(card.drawn).not.toHaveBeenCalled();
  says({ v: 1, type: 'look', look });
  expect(document.documentElement.style.getPropertyValue('--paper')).toBe('#fff8f0');
  expect(card.drawn).toHaveBeenCalledOnce();
  says({ v: 1, type: 'language', language: 'es-US' });
  expect(await screen.findByText('Para Bea, b•••@example.com')).toBeTruthy();
  expect(document.documentElement.lang).toBe('es');
});

it('can be tried again when the server was busy for a moment', async () => {
  open({ [SHOW]: [refused('too_many_requests'), shown] });
  says(hello);
  await press('Try again');
  expect(await screen.findByRole('button', { name: 'Pay $96.30' })).toBeTruthy();
});

it('says that the time is over when a card came too late', async () => {
  open({
    [SHOW]: [shown, at({ type: 'over' })],
    [PAY]: [refused('needs_sign_in')],
  });
  says(hello);
  await press('Pay $96.30');
  await waitFor(() => {
    expect(told()).toContainEqual({ v: 1, type: 'over' });
  });
  expect(screen.queryByRole('button')).toBeNull();
});

it('says that a bill is still owed when no other card can be tried', async () => {
  open({ [SHOW]: [{ ...at({ type: 'declined', try_again: false }), is_bill: true }] });
  says(hello);
  expect(await alertText()).toContain('the bill is still open');
});

it('looks again by itself when the time is over', async () => {
  open({
    [SHOW]: [{ ...shown, ends_at: '2027-01-05T14:29:59.1Z' }, at({ type: 'over' })],
  });
  says(hello);
  expect(await alertText()).toContain('time to pay is over');
});

it('is busy for as long as a card is asked', async () => {
  open({
    [SHOW]: [shown, at({ type: 'working' })],
    [PAY]: [{ type: 'working' }],
  });
  says(hello);
  await press('Pay $96.30');
  await screen.findByRole('status');
  const busy = told().filter(({ type }) => type === 'busy');
  expect(busy).toEqual([{ v: 1, type: 'busy', busy: true }]);
});
