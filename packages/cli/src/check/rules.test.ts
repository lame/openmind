import { expect, it } from 'vitest';
import type { Fields } from '../json.ts';
import type { Shown, Spot, Visit } from './browser.ts';
import { factsOf } from './facts.ts';
import { clocksIn, money, moneyIn } from './reading.ts';
import * as rules from './rules.ts';

const OURS = 'https://book.example.com';
const session = (service_id: string, starts_at: string, ends_at: string): Fields => ({
  service_id,
  when: { starts_at, ends_at },
});
const product = (name: string, price: number | null, more: Fields = {}): Fields => ({
  copy: { en: { name } },
  currency: 'USD',
  price,
  new_client_price: null,
  tax_rate_millionths: 70_000,
  terms: { type: 'pack', uses: 10 },
  ...more,
});

/** Two classes by the clock of New York, and what is sold. */
const SNAPSHOT: Fields = {
  facts: {
    studios: { items: [{ studio_id: 'stu_1', time_zone: 'America/New_York' }] },
    services: {
      items: [
        { service_id: 'svc_1', copy: { en: { name: 'Flow' }, es: { name: 'Fluir' } } },
        { service_id: 'svc_2', copy: { en: { name: 'Slow Flow' } } },
        { service_id: 'svc_3', copy: { en: { name: 'Not planned' } } },
      ],
    },
    products: {
      items: [
        product('Ten visits', 15_000, { new_client_price: 12_000 }),
        product('Gift card', null),
        product('One visit', 2_000, { terms: { type: 'drop_in' } }),
        product('A year', 120_000, {
          terms: {
            type: 'membership',
            every: { type: 'years', count: 1 },
            uses: { type: 'unlimited' },
          },
        }),
        product('Eight a month', 12_000, {
          terms: {
            type: 'membership',
            every: { type: 'months', count: 1 },
            uses: { type: 'count', count: 8 },
          },
        }),
      ],
    },
  },
  schedules: [
    {
      studio_id: 'stu_1',
      from: '2027-01-04',
      to: '2027-01-17',
      sessions: [
        session('svc_1', '2027-01-05T14:30:00Z', '2027-01-05T15:30:00Z'),
        session('svc_2', '2027-01-06T23:00:00Z', '2027-01-07T00:00:00Z'),
      ],
    },
  ],
};
const facts = factsOf(SNAPSHOT);

const spot = (name: string, ...texts: readonly (string | readonly [string, string])[]): Spot => ({
  name,
  where: '#here',
  around: texts.map((one) =>
    typeof one === 'string' ? { text: one, times: [] } : { text: one[0], times: [one[1]] },
  ),
});
const seen = (found: readonly rules.Finding[]) => found.map((one) => one.seen);

it('reads amounts and times as people write them', () => {
  const amounts = (text: string, currency = 'USD') =>
    moneyIn(text, currency).map(({ amount }) => amount);
  expect(amounts('$1,500 or $15.5')).toEqual([150_000, 1_550]);
  expect(amounts('USD 20')).toEqual([2_000]);
  // What a person sees at once is one of the ways to read it.
  for (const text of ['Pack of 10 $150', '150 $ 10 visits', '10 $ 150.00']) {
    expect(amounts(text), text).toContain(15_000);
  }
  expect(amounts('1 500,00 €', 'EUR')).toContain(150_000);
  expect(amounts('Save $30, or $30 off, ahorra $30')).toEqual([]);
  expect(amounts('1.500,00 € (10 visits, 3 months)', 'EUR')).toContain(150_000);
  // Its hundredths are seldom written, and counted all the same.
  expect(amounts('COP 15,000', 'COP')).toEqual([1_500_000]);
  expect(money(1_500_000, 'COP')).toBe('COP\u00a015,000.00');
  const clocks = (text: string) => clocksIn(text).map(({ at }) => at);
  expect(clocks('9:30 AM, 12 p.m., 12:05 am, 21:30')).toEqual([[570], [720], [5], [1_290]]);
  expect(clocks('9 a. m., 8:00:00 PM, 09:30')).toEqual([[540], [1_200], [570]]);
  // Which half of the day is meant stands elsewhere, as in "Tuesday evening".
  expect(clocks('6:00 de la tarde')).toEqual([[360, 1_080]]);
  expect(clocks('30 AM, 9:75, 13 PM')).toEqual([]);
  expect(clocks('10 visits for $9.30 in 60 minutes, until 2027')).toEqual([]);
});

it('tells a wrong price, and lets each true one stand', () => {
  const said = (...texts: string[]) => seen(rules.prices([spot('Ten visits', ...texts)], facts));
  expect(said('Ten visits', 'Ten visits $140')).toEqual(['Ten visits: $140']);
  for (const price of [
    '10 $150',
    'Save $30! $150',
    '$150',
    '$150.00 plus tax',
    '$160.50 with tax',
    '$15 each',
    '$120 at first',
  ]) {
    expect(said('Ten visits', `Ten visits ${price}`)).toEqual([]);
  }
  // Nearer to another name, it is no longer about this one.
  expect(said('Ten visits', 'Ten visits One visit $20')).toEqual([]);
  expect(said('Ten visits', 'Ten visits, for a year')).toEqual([]);
  expect(rules.prices([spot('A year', 'A year $100 / month')], facts)).toEqual([]);
  expect(rules.prices([spot('Eight a month', 'Eight a month $15 each')], facts)).toEqual([]);
  expect(rules.prices([spot('Gift card', 'Gift card $50')], facts)).toEqual([]);
});

it('tells a class at another time, or by another clock', () => {
  const said = (name: string, ...texts: (string | readonly [string, string])[]) =>
    seen(rules.times([spot(name, ...texts)], facts));
  expect(said('Flow', 'Flow', 'Flow, 9:30 to 10:30 AM')).toEqual([]);
  expect(said('Fluir', 'Fluir 9:30 a. m.')).toEqual([]);
  expect(said('Slow Flow', 'Slow Flow 18:00')).toEqual([]);
  expect(said('Flow', 'Flow 10:00 AM')).toEqual(['Flow: 10:00 AM']);
  // The clock of a visitor in India.
  expect(said('Flow', ['Flow 8:00 PM', '2027-01-05T14:30:00Z'])).toEqual(['Flow: 8:00 PM']);
  const wrong = '2027-01-05T15:00:00Z';
  expect(said('Flow', ['Flow at 9:30 AM', wrong])).toEqual([`Flow: ${wrong}`]);
  // Beyond the schedule nobody knows.
  expect(said('Flow', ['Flow in May', '2027-05-05T15:00:00Z'])).toEqual([]);
  expect(said('Flow', 'Slow Flow 6:00 PM')).toEqual([]);
  expect(said('Not planned', 'Not planned 5:00 AM')).toEqual([]);
});

const shown = (more: Partial<Shown>): Shown => ({
  ...{ spots: [], told: [], fields: [], frames: [], policies: [] },
  ...more,
});
const visit = (more: Partial<Visit>): Visit => ({
  ...{ address: 'https://www.example.com/', failed: null, sources: [], asked: [], came: [] },
  ...{ blocked: [], refused: [], errors: [], policies: [], unreachable: [] },
  look: () => Promise.resolve(shown({})),
  ...more,
});

it('holds what search engines are told to the schedule', () => {
  const event = (startDate: string) =>
    JSON.stringify({ '@graph': [{ '@type': 'Event', name: 'Flow', startDate }] });
  const told = [event('2027-01-05T09:30:00-05:00'), event('2027-01-05T09:30:00Z'), 'no JSON'];
  expect(seen(rules.told(shown({ told }), facts))).toEqual(['Flow: 2027-01-05T09:30:00Z']);
  const offer = (price: string) =>
    JSON.stringify({ name: 'Ten visits', offers: { price, priceCurrency: 'USD' } });
  const prices = [offer('150.00'), offer('140')];
  expect(seen(rules.told(shown({ told: prices }), facts))).toEqual(['Ten visits: 140 USD']);
});

it('knows whether a policy lets us in', () => {
  const lets = (policy: string, directive = 'frame-src') => rules.letsIn(policy, directive, OURS);
  expect(lets("script-src 'self'")).toBe(true);
  expect(lets("default-src 'self'")).toBe(false);
  expect(lets("default-src 'none'; child-src https://book.example.com")).toBe(true);
  for (const source of [
    '*',
    'https:',
    'book.example.com',
    'https://*.example.com',
    `${OURS}:*`,
    ...['https://*', `${OURS}:443`, 'HTTPS://Book.Example.com', 'http://book.example.com'],
  ]) {
    expect(lets(`frame-src 'self' ${source}`), source).toBe(true);
  }
  for (const source of ["'none'", '*.book.example.com', `${OURS}:81`, 'https://other.example']) {
    expect(lets(`frame-src ${source}`), source).toBe(false);
  }
});

it('believes the browser before it reads a policy', () => {
  const where = (more: Partial<Visit>) =>
    rules.policies(visit(more), shown({}), OURS).map((one) => one.where);
  const script = { kind: 'Script', address: `${OURS}/sdk/v1.js` };
  const policies = ["default-src * ; frame-src 'self'; script-src 'nonce-a' 'strict-dynamic'"];
  expect(where({ policies, came: [script] })).toEqual(['frame-src']);
  expect(where({ policies, blocked: [script] })).toEqual(['script-src', 'frame-src']);
  // A page that asks by itself loads no script of ours.
  expect(where({ policies: ["script-src 'self'"] })).toEqual([]);
});

it('tells mistakes of the page from everyday refusals', () => {
  const refused = ['origin_not_listed', 'session_full', 'wrong_fields'].map((code) => ({
    address: `${OURS}/api/v1/public/${code}`,
    status: 409,
    body: JSON.stringify({ code }),
  }));
  const elsewhere = { address: 'https://other.example/a', status: 404, body: 'none' };
  const found = rules.calls(visit({ refused: [...refused, elsewhere] }), OURS);
  expect(seen(found)).toEqual(['origin_not_listed', 'wrong_fields']);
});

it('finds fields and forms for cards that are not ours', () => {
  const field = (about: string) => ({ where: about, about });
  const bad = ['autocomplete=cc-number a', 'autocomplete= card_number', 'autocomplete= CVC'];
  const good = [
    'autocomplete=email Email',
    'autocomplete= gift_card_code',
    ...['autocomplete= Gift card number', 'autocomplete= Número de tarjeta de regalo'],
    ...['autocomplete=one-time-code Security code', 'autocomplete= Security code from your email'],
    'autocomplete=name',
  ];
  const fields = [...bad, ...good].map(field);
  const frames = ['https://js.stripe.com/v3/', `${OURS}/pay/box#t`, 'https://maps.example/'];
  const found = rules.cards(shown({ fields, frames }));
  expect(found.map(({ where }) => where)).toEqual([...bad, 'iframe']);
});

it('finds keys, and does not print them', () => {
  const id = '00000000010000000000000000';
  const proof = 'aB3'.repeat(15).slice(0, 43);
  const keys = [`sk_live_${proof}`, `osk.sik_${id}.sit_${id}.1.${proof}`, `omk.${proof}`];
  const text = `let a = ${JSON.stringify(keys)}; oma.addEventListener('x');
    ost.__SECRET_INTERNALS_DO_NOT_USE_OR_YOU_WILL_BE_FIRED; omk.${'aLongNameOfAFunction'.repeat(3)}();`;
  const address = 'https://www.example.com/a.js';
  const found = rules.secrets(visit({ sources: [{ address, text }] }));
  expect(seen(found)).toEqual(['sk_live_…', 'osk.sik_…', 'omk.aB3a…']);
  expect(JSON.stringify(found)).not.toContain(proof);
  const long = 'a-oma.'.repeat(100_000);
  expect(rules.secrets(visit({ sources: [{ address, text: long }] }))).toEqual([]);
});
