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
let ownOrigin = '';
let ownCookie = '';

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

async function ownPost(path: string, input: object): Promise<unknown> {
  presses += 1;
  const response = await tryOut.fetch(path, {
    method: 'POST',
    headers: {
      cookie: ownCookie,
      Origin: ownOrigin,
      'Idempotency-Key': `a-press-in-the-try-out-${String(presses)}`,
    },
    body: JSON.stringify(input),
  });
  const answer: unknown = await response.json();
  expect(response.status, JSON.stringify(answer)).toBe(200);
  return answer;
}

async function ownGet(path: string): Promise<unknown> {
  const response = await tryOut.fetch(path, {
    headers: { cookie: ownCookie, Origin: ownOrigin },
  });
  const answer: unknown = await response.json();
  expect(response.status, JSON.stringify(answer)).toBe(200);
  return answer;
}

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
  ownOrigin = (await tryOut.listen()).url.origin;
  await post('/api/try-out/fill', facts instanceof Object ? facts : {});
  const session = '/api/v1/sites/session';
  const started = await onPage(`${session}/start`, { email: CLIENT });
  const challenge_id = textAt(started, 'challenge_id');
  const typed = { type: 'code', challenge_id, code: await codeFromMail() };
  token = textAt(await onPage(`${session}/finish`, typed), 'token');
  const ownChallenge = textAt(
    await post('/api/v1/auth/email/start', { email: CLIENT, language: 'en' }),
    'challenge_id',
  );
  presses += 1;
  const ownFinished = await tryOut.fetch('/api/v1/auth/email/finish', {
    method: 'POST',
    headers: { 'Idempotency-Key': `a-press-in-the-try-out-${String(presses)}` },
    body: JSON.stringify({
      challenge_id: ownChallenge,
      code: await codeFromMail(),
      client: 'web',
    }),
  });
  const ownAnswer: unknown = await ownFinished.json();
  expect(ownFinished.status, JSON.stringify(ownAnswer)).toBe(200);
  ownCookie = ownFinished.headers.get('Set-Cookie')?.split(';')[0] ?? '';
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

/** An order on our own page, with its card form already open. */
async function ownOrder() {
  const line = { product_id, quantity: 1 };
  const started = await ownPost('/api/v1/checkout/start', { studio_id, lines: [line] });
  const order_id = textAt(started, 'order', 'order_id');
  const cardForm = () => ownGet(`/api/v1/checkout/card-form?order_id=${order_id}`);
  await expect
    .poll(async () => at(await cardForm(), ['client_secret']), { timeout: 60_000, interval: 100 })
    .not.toBeNull();
  const form = await cardForm();
  expect(at(form, ['is_try_out'])).toBe(true);
  return { order_id, secret: textAt(form, 'client_secret'), cardForm };
}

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
  const typed = JSON.stringify({ secret: 'pi_1_secret', card: 'good' });
  expect((await real.fetch('/api/try-out/card', { method: 'POST', body: typed })).status).toBe(404);
});

it('pays with the good card on our own page', async () => {
  const { order_id, secret } = await ownOrder();
  expect(await post('/api/try-out/card', { secret, card: 'good' })).toEqual({ now: 'taken' });
  const checked = await ownPost('/api/v1/checkout/check', { order_id });
  expect(textAt(checked, 'order', 'state')).toBe('paid');
});

it('takes another card after one was declined on our own page', async () => {
  const { order_id, secret } = await ownOrder();
  expect(await post('/api/try-out/card', { secret, card: 'empty' })).toEqual({ now: 'declined' });
  expect(await post('/api/try-out/card', { secret, card: 'good' })).toEqual({ now: 'taken' });
  const checked = await ownPost('/api/v1/checkout/check', { order_id });
  expect(textAt(checked, 'order', 'state')).toBe('paid');
});

it('asks the bank on our own page, which can say no and then yes', async () => {
  const { order_id, secret } = await ownOrder();
  expect(await post('/api/try-out/card', { secret, card: 'careful' })).toEqual({
    now: 'bank_asks',
  });
  await post('/api/try-out/bank', { secret, good: false });
  expect(await post('/api/try-out/card', { secret, card: 'careful' })).toEqual({
    now: 'bank_asks',
  });
  await post('/api/try-out/bank', { secret, good: true });
  const checked = await ownPost('/api/v1/checkout/check', { order_id });
  expect(textAt(checked, 'order', 'state')).toBe('paid');
});

it('is paid later with the late card on our own page, without another check', async () => {
  const { order_id, secret, cardForm } = await ownOrder();
  expect(await post('/api/try-out/card', { secret, card: 'late' })).toEqual({ now: 'taken' });
  const checked = await ownPost('/api/v1/checkout/check', { order_id });
  expect(textAt(checked, 'payment', 'state')).toBe('processing');
  await expect
    .poll(async () => at(await cardForm(), ['state']), { timeout: 60_000, interval: 500 })
    .toBe('succeeded');
}, 90_000);

it('saves a card on our own page', async () => {
  const listed = async () => {
    const answer = await ownPost('/api/v1/payment-methods/check', { studio_id });
    const items = at(answer, ['items']);
    if (!Array.isArray(items)) {
      throw new Error(JSON.stringify(answer));
    }
    return items.length;
  };
  const before = await listed();
  const form = await ownGet(`/api/v1/payment-methods/form?studio_id=${studio_id}`);
  expect(at(form, ['is_try_out'])).toBe(true);
  const secret = textAt(form, 'client_secret');
  expect(await post('/api/try-out/card', { secret, card: 'good' })).toEqual({ now: 'taken' });
  expect(await listed()).toBe(before + 1);
});

// This has to stay last: after these declines the client is asked for the check in every order.
it('asks for the made-up robot check after five declined cards, and takes only its answer', async () => {
  let robot_check: unknown = null;
  for (let tries = 0; tries < 5 && robot_check === null; tries += 1) {
    const current = await order();
    robot_check = at(await current.shows(), ['robot_check']);
    for (let decline = 0; decline < 5 && robot_check === null; decline += 1) {
      await current.pay(card('empty'));
      robot_check = at(await current.shows(), ['robot_check']);
    }
  }
  expect(robot_check).toBe('made-up');

  const line = { product_id, quantity: 1 };
  const started = await onPage('/api/v1/checkout/start', { studio_id, lines: [line] });
  const address = textAt(started, 'box', 'url');
  const Authorization = `Ticket ${new URL(address, 'http://localhost').hash.slice(1)}`;
  const shows = async (): Promise<unknown> =>
    (await tryOut.fetch(`${BOX}/show`, { headers: { Authorization } })).json();
  expect(at(await shows(), ['robot_check'])).toBe('made-up');
  const payBox = async (input: object) => {
    presses += 1;
    return tryOut.fetch(`${BOX}/pay`, {
      method: 'POST',
      headers: {
        Authorization,
        'Idempotency-Key': `a-press-in-the-try-out-${String(presses)}`,
      },
      body: JSON.stringify(input),
    });
  };
  for (const input of [{ with: card('good') }, { with: card('good'), robot_answer: 'a guess' }]) {
    const response = await payBox(input);
    const body: unknown = await response.json();
    expect(response.status, JSON.stringify(body)).toBe(409);
    expect(body).toMatchObject({ code: 'needs_robot_check' });
  }
  const paid = await payBox({ with: card('good'), robot_answer: 'made-up-person' });
  const body: unknown = await paid.json();
  expect(paid.status, JSON.stringify(body)).toBe(200);
  await expect
    .poll(async () => at(await shows(), ['now', 'type']), { timeout: 60_000, interval: 100 })
    .not.toBe('working');
  expect(at(await shows(), ['now'])).toEqual({ type: 'paid' });
});
