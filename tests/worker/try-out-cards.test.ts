import { afterAll, beforeAll, expect, it, vi } from 'vitest';
import { serve } from './server.ts';
import { at, classFor, openStudio, textAt } from './studio.ts';

const real = serve('crates/api/wrangler.jsonc');
const tryOut = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
const PAGE = 'http://localhost:3000';
const CLIENT = 'client@example.com';
const BOX = '/api/v1/checkout/box';
let studio_id = '';
let product_id = '';
let token = '';

let presses = 0;
async function post(path: string, input: object, headers: Record<string, string> = {}) {
  presses += 1;
  const response = await tryOut.fetch(path, {
    method: 'POST',
    headers: { 'Idempotency-Key': `a-press-in-the-try-out-${String(presses)}`, ...headers },
    body: JSON.stringify(input),
  });
  const answer: unknown = await response.json();
  expect(response.status, JSON.stringify(answer)).toBe(200);
  return answer;
}
const onPage = (path: string, input: object) =>
  post(path, input, { Origin: PAGE, ...(token !== '' && { Authorization: `Bearer ${token}` }) });

const codes = new Set<string>();
/** The newest code that was not used yet. */
async function codeFromMail(): Promise<string> {
  const read = async () => {
    const mail = await (await tryOut.fetch(`/api/try-out/mail?to=${CLIENT}`)).text();
    const all = [...mail.matchAll(/\b\d{4} \d{4}\b/g)].map(([found]) => found);
    const code = all.find((one) => !codes.has(one));
    if (code === undefined) {
      throw new Error('no new code yet');
    }
    return code;
  };
  const code = await vi.waitFor(read, { timeout: 20_000, interval: 200 });
  codes.add(code);
  return code;
}

beforeAll(async () => {
  const owner = await openStudio(real);
  await owner.post('/api/v1/company/go-live', {});
  ({ studio_id } = await classFor(owner, 7));
  await owner.post('/api/v1/studios/open', { studio_id });
  const terms = {
    type: 'pack',
    uses: 10,
    valid: { starts: 'purchase', lasts: { type: 'forever' } },
  };
  const copy = { en: { name: 'Ten visits' } };
  const product = { terms, copy, on_sale: true, coverage: [{}], price: 15_000 };
  await owner.post('/api/v1/products/create', product);
  const facts: unknown = await (await real.fetch('/api/v1/public/snapshot')).json();
  product_id = textAt(facts, 'facts', 'products', 'items', 0, 'product_id');
  await tryOut.listen();
  await post('/api/try-out/fill', facts instanceof Object ? facts : {});
  const session = '/api/v1/sites/session';
  const challenge_id = textAt(await onPage(`${session}/start`, { email: CLIENT }), 'challenge_id');
  const typed = { type: 'code', challenge_id, code: await codeFromMail() };
  token = textAt(await onPage(`${session}/finish`, typed), 'token');
}, 120_000);
afterAll(() => Promise.all([real.close(), tryOut.close()]));

/** An order, and the calls of its box. */
async function order() {
  const line = { product_id, quantity: 1 };
  const started = await onPage('/api/v1/checkout/start', { studio_id, lines: [line] });
  const address = textAt(started, 'box', 'url');
  const Authorization = `Ticket ${new URL(address, 'http://localhost').hash.slice(1)}`;
  const order_id = textAt(started, 'order', 'order_id');
  const box = (part: string, input: object, more: Record<string, string> = {}) =>
    post(`${BOX}/${part}`, input, { Authorization, ...more });
  const shows = async (): Promise<unknown> =>
    (await tryOut.fetch(`${BOX}/show`, { headers: { Authorization } })).json();
  /** What the box shows once the card was asked. */
  const settled = async () => {
    await expect
      .poll(async () => at(await shows(), ['now', 'type']), { timeout: 60_000, interval: 100 })
      .not.toBe('working');
    return at(await shows(), ['now']);
  };
  const pay = async (input: object, more?: Record<string, string>) => {
    await box('pay', { with: input }, more);
    return settled();
  };
  const state = async () =>
    at(await onPage('/api/v1/checkout/check', { order_id }), ['order', 'state']);
  return { box, shows, settled, pay, state };
}
const card = (kind: string) => ({
  type: 'new_card',
  confirmation_token: `ctoken_${kind}`,
  email: null,
});

it('is paid with the good card, after another one was declined', async () => {
  const { shows, pay, state } = await order();
  const facts = { is_try_out: true, public_key: 'pk_test_try_out_studio', has_saved_card: true };
  expect(await shows()).toMatchObject({ ...facts, now: { type: 'ready' } });
  expect(await pay(card('empty'))).toEqual({ type: 'declined', try_again: true });
  expect(await pay(card('good'))).toEqual({ type: 'paid' });
  expect(await state()).toBe('paid');
});

it('asks at the made-up bank, which can say no and then yes', async () => {
  const { box, pay, settled, state } = await order();
  for (const good of [false, true]) {
    const secret = textAt(await pay(card('careful')), 'client_secret');
    await post('/api/try-out/bank', { secret, good });
    await box('go-on', {});
    expect(await settled()).toMatchObject({ type: good ? 'paid' : 'declined' });
  }
  expect(await state()).toBe('paid');
});

it('finds out late that the late card paid', async () => {
  const { pay, state } = await order();
  const begun = performance.now();
  expect(await pay(card('late'))).toEqual({ type: 'paid' });
  expect(performance.now() - begun).toBeGreaterThan(1_000);
  expect(await state()).toBe('paid');
}, 70_000);

it('has a client who kept two cards, and pays with one after a code by email', async () => {
  const { box, pay, state } = await order();
  await box('saved-card/start', {});
  const opened = await box('saved-card/open', { code: await codeFromMail() });
  expect(opened).toMatchObject({ cards: [{ last4: '4242' }, { last4: '0005' }] });
  const saved = { type: 'saved_card', card_id: textAt(opened, 'cards', 1, 'card_id') };
  const secret = { 'Openmind-Card-Secret': textAt(opened, 'secret') };
  expect(await pay(saved, secret)).toEqual({ type: 'paid' });
  expect(await state()).toBe('paid');
});

it('is not found in a real one', async () => {
  const body = JSON.stringify({ secret: 'pi_1_secret', good: true });
  expect((await real.fetch('/api/try-out/bank', { method: 'POST', body })).status).toBe(404);
});
