// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { madeUp } from './testing.ts';

// The page of the README, as it stands there, with a made-up Openmind.
const EXAMPLE = '../example/class.js';
const SESSION = '/api/v1/sites/session';
const signedIn = {
  type: 'signed_in',
  token: 'one',
  site_session_id: 'sss_1',
  ends_at: '2999-01-05T13:00:00Z',
  renews: false,
  new_here: false,
};
const place = { booking_id: 'bkg_1', session_id: 'ses_1', state: 'held', kept_until: null };
const order = { order_id: 'ord_1', state: 'awaiting_payment' };
const box = { url: 'https://book.example.com/pay/box#obt.1', ends_at: '2999-01-05T13:00:00Z' };
let isKept = false;
let checkout: Readonly<Record<string, unknown>> = { order, payment: null, place, box };

beforeEach(() => {
  document.body.innerHTML = '<div id="book" data-studio="stu_1" data-session="ses_1"></div>';
  const { fetch } = madeUp({
    '/api/v1/public/sites/here': { listed: true },
    [`${SESSION}/start`]: { challenge_id: 'cha_1', minutes: 10 },
    [`${SESSION}/finish`]: signedIn,
    [`${SESSION}/who`]: { given_name: 'Ana', family_name: '', forms_to_sign: 0 },
    '/api/v1/products': { items: [{ product_id: 'prd_1', copy: { en: { name: 'Ten visits' } } }] },
    '/api/v1/bookings/options': () =>
      isKept
        ? { outlook: 'booked', state: 'held', booking_id: 'bkg_1', offers: ['prd_1'] }
        : { outlook: 'pay_now', offers: ['prd_1'] },
    '/api/v1/bookings/create': () => {
      isKept = true;
      return place;
    },
    '/api/v1/checkout/start': () => checkout,
    '/api/v1/checkout/check': () => checkout,
  });
  vi.stubGlobal('fetch', fetch);
});
afterEach(() => {
  vi.unstubAllGlobals();
});

const type = (name: string, text: string): void => {
  const field = document.querySelector<HTMLInputElement>(`input[name=${name}]`);
  if (field === null) {
    throw new Error(`no field ${name}`);
  }
  field.value = text;
  field.form?.requestSubmit();
};
const shows = (words: string) =>
  vi.waitFor(() => {
    expect(document.body.textContent).toContain(words);
  });

it('books a class for someone who signs in and pays', async () => {
  await import(/* @vite-ignore */ EXAMPLE);
  await shows('Email');
  type('email', 'ana@example.com');
  await shows('We sent a code to ana@example.com.');
  type('code', '1234 5678');
  await shows('Buy: Ten visits');
  document.querySelector('button')?.click();
  await shows('Give up');
  const frame = document.querySelector('iframe');
  expect(frame?.src).toBe(box.url);

  checkout = { order: { ...order, state: 'paid' }, place: { ...place, state: 'booked' } };
  const said = new MessageEvent('message', {
    data: { v: 1, type: 'look_now' },
    origin: 'https://book.example.com',
  });
  Object.defineProperty(said, 'source', { value: frame?.contentWindow });
  window.dispatchEvent(said);
  await shows('You are booked.');
  expect(document.querySelector('iframe')).toBeNull();
});
