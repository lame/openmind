import { createDecipheriv, createHash, createHmac, hkdfSync, randomBytes } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { setTimeout } from 'node:timers/promises';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { ROOT_SECRET, serve } from './server.ts';
import { at, mailSince, numberAt, openStudio, textAt, type Owner } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const NEW = 'https://new.example.com';
const ELSEWHERE = 'https://elsewhere.example';
const VISITOR = '203.0.113.7';
const STRIPE_SECRET = `rk_test_51AbCdEfGhIjKlMn${'x'.repeat(30)}`;
const STRIPE_PUBLIC = `pk_test_51AbCdEfGhIjKlMn${'y'.repeat(30)}`;
const ROOT = Buffer.from(ROOT_SECRET, 'base64url');

interface Files {
  put(name: string, value: string): Promise<unknown>;
}

interface Env extends Record<string, unknown> {
  readonly FILES: Files;
}

interface Forwarded {
  readonly method: string;
  readonly url: string;
  readonly headers: Headers;
}

const forwarded: Forwarded[] = [];
let stripeCalls = 0;
let holdStripe = false;
let stripeReached: (() => void) | undefined;
let releaseHold: (() => void) | undefined;
let stripeGate: Promise<void> = Promise.resolve();

const server = serve(CONFIG);
const realFetch = globalThis.fetch.bind(globalThis);

function urlOf(input: string | URL | Request): URL {
  if (typeof input === 'string') {
    return new URL(input);
  }
  if (input instanceof URL) {
    return input;
  }
  return new URL(input.url);
}

function newSide(url: URL, init?: RequestInit): Response {
  const headers = new Headers(init?.headers);
  forwarded.push({ method: init?.method ?? 'GET', url: url.href, headers });
  return new Response(JSON.stringify({ served: 'new', path: url.pathname, search: url.search }), {
    headers: { 'Content-Type': 'application/json', 'X-New-Side': 'yes' },
  });
}

async function stripe(url: URL, init?: RequestInit): Promise<Response> {
  stripeCalls += 1;
  if (holdStripe && url.pathname === '/v1/payment_intents') {
    holdStripe = false;
    stripeReached?.();
    stripeReached = undefined;
    await stripeGate;
  }
  if (url.pathname === '/v1/webhook_endpoints' && init?.method === 'POST') {
    return Response.json({ secret: 'whsec_example_secret' });
  }
  if (url.pathname === '/v1/confirmation_tokens/ctoken_none') {
    return Response.json({ error: {} }, { status: 404 });
  }
  return Response.json({ data: [], has_more: false });
}

globalThis.fetch = async (input: string | URL | Request, init?: RequestInit): Promise<Response> => {
  const url = urlOf(input);
  if (url.origin === NEW) {
    return newSide(url, init);
  }
  if (url.hostname === 'api.stripe.com') {
    return stripe(url, init);
  }
  return realFetch(input, init);
};

function pauseStripe(): Promise<void> {
  holdStripe = true;
  stripeGate = new Promise((done) => {
    releaseHold = done;
  });
  return new Promise((reached) => {
    stripeReached = reached;
  });
}

function releaseStripe(): void {
  releaseHold?.();
  releaseHold = undefined;
}

function derive(secret: Buffer, salt: string, info: string, bytes = 32): Buffer {
  return Buffer.from(hkdfSync('sha256', secret, Buffer.from(salt), Buffer.from(info), bytes));
}

function ticketParts(ticket: string): { secret: Buffer; from: string } {
  const prefix = 'openmind-move-1.';
  const body = ticket.startsWith(prefix) ? ticket.slice(prefix.length) : ticket;
  const cut = body.indexOf('.');
  if (cut < 0) {
    throw new Error('not a ticket');
  }
  return { secret: Buffer.from(body.slice(0, cut), 'base64url'), from: body.slice(cut + 1) };
}

function takeOf(ticket: string): string {
  return derive(ticketParts(ticket).secret, 'openmind move', 'take').toString('base64url');
}

function openRoot(ticket: string, sealed: string): Buffer {
  const { secret, from } = ticketParts(ticket);
  const key = derive(secret, 'openmind move', 'root key');
  const prefix = 'openmind-move-1.';
  const body = sealed.startsWith(prefix) ? sealed.slice(prefix.length) : sealed;
  const whole = Buffer.from(body, 'base64url');
  const nonce = whole.subarray(0, 12);
  const tag = whole.subarray(whole.length - 16);
  const hidden = whole.subarray(12, whole.length - 16);
  const cipher = createDecipheriv('chacha20-poly1305', key, nonce, { authTagLength: 16 });
  cipher.setAAD(Buffer.from(`openmind-move-1\n${from}`), { plaintextLength: 32 });
  cipher.setAuthTag(tag);
  return Buffer.concat([cipher.update(hidden), cipher.final()]);
}

function stopToken(person: string): string {
  const key = derive(ROOT, 'openmind', 'stop marketing', 64);
  const mac = createHmac('sha256', key).update(person).digest('base64url');
  return `${person}.${mac}`;
}

function passedMark(
  network: string,
  times: number,
  atMs: number,
  signed: { readonly method: string; readonly path: string },
) {
  const hidden = `openmind-passed-1\n${network}\n${times}\n${signed.method}\n${signed.path}\n${atMs}`;
  const key = derive(ROOT, 'openmind', 'passed on', 64);
  const mac = createHmac('sha256', key).update(hidden).digest('base64url');
  return `openmind-passed-1.${Buffer.from(network).toString('base64url')}.${times}.${atMs}.${mac}`;
}

function verifyPassed(
  header: string,
  method: string,
  path: string,
): { network: string; times: number } {
  const parts = header.split('.');
  const [start, network, times, atMs, mac] = parts;
  expect(parts).toHaveLength(5);
  expect(start).toBe('openmind-passed-1');
  const decoded = Buffer.from(network ?? '', 'base64url').toString();
  const hidden = `openmind-passed-1\n${decoded}\n${times ?? ''}\n${method}\n${path}\n${atMs ?? ''}`;
  const key = derive(ROOT, 'openmind', 'passed on', 64);
  const expected = createHmac('sha256', key).update(hidden).digest('base64url');
  expect(mac).toBe(expected);
  expect(times).toMatch(/^[1-3]$/);
  return { network: decoded, times: Number(times) };
}

function headerOf(headers: Headers, name: string): string {
  const value = headers.get(name);
  if (value === null) {
    throw new Error(`no header ${name}`);
  }
  return value;
}

function forwardedAt(index: number): Forwarded {
  const found = forwarded[index];
  if (found === undefined) {
    throw new Error(`no forwarded request ${index}`);
  }
  return found;
}

function bearer(claim: string): Record<string, string> {
  return { Authorization: `Bearer ${claim}` };
}

async function movePost(path: string, claim: string | null, input: object) {
  const headers: Record<string, string> = { 'Content-Type': 'application/json' };
  if (claim !== null) {
    headers['Authorization'] = `Bearer ${claim}`;
  }
  return server.fetch(`/api/move/${path}`, {
    method: 'POST',
    headers,
    body: JSON.stringify(input),
  });
}

function moveGet(path: string, claim: string) {
  return server.fetch(`/api/move/${path}`, { headers: bearer(claim) });
}

async function moveState(claim: string): Promise<unknown> {
  const response = await moveGet('state', claim);
  expect(response.status).toBe(200);
  return response.json();
}

async function refused(response: { json(): Promise<unknown> }, code: string, reason?: string) {
  const body: unknown = await response.json();
  expect(at(body, ['code'])).toBe(code);
  if (reason !== undefined) {
    expect(at(body, ['params', 'reason'])).toBe(reason);
  }
}

async function waitForState(claim: string, wanted: string): Promise<unknown> {
  let shown: unknown = null;
  await expect
    .poll(
      async () => {
        shown = await moveState(claim);
        return at(shown, ['state']);
      },
      { timeout: 30_000 },
    )
    .toBe(wanted);
  return shown;
}

async function waitForBackup(claim: string, since: string): Promise<string> {
  let found = '';
  await expect
    .poll(
      async () => {
        const state = await moveState(claim);
        if (at(state, ['is_backing_up']) === true) {
          return '';
        }
        const newest = at(state, ['newest_backup']);
        const id = at(newest, ['id']);
        const began = at(newest, ['began_at']);
        if (
          typeof id === 'string' &&
          typeof began === 'string' &&
          Date.parse(began) >= Date.parse(since)
        ) {
          found = id;
          return id;
        }
        return '';
      },
      { timeout: 60_000 },
    )
    .not.toBe('');
  return found;
}

async function uploadPicture(owner: Owner): Promise<Buffer> {
  const picture = longPicture();
  const sent = await server.fetch('/api/v1/marketing/media/file?title=Light', {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: owner.origin },
    body: new Uint8Array(picture),
  });
  expect(sent.status).toBe(200);
  return picture;
}

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  await server.listen();
});

afterAll(async () => {
  globalThis.fetch = realFetch;
  await server.close();
});

it('moves the studio to a new side, keeps its noes while stopped, and passes visitors on', async () => {
  const owner = await openStudio(server);
  const env = await server.getWorker<Env>().getEnv();
  await env.FILES.put('upkeep/door/not-listed', 'open');

  const person = textAt(await owner.get('/api/v1/me'), 'person_id');
  const merchant = textAt(await owner.get('/api/v1/card-accounts'), 'items', 0, 'merchant_id');
  const picture = await uploadPicture(owner);
  await owner.post('/api/v1/me/consents/set', { marketing_email: true });

  const made: unknown = await owner.post('/api/v1/moves/ticket', {});
  const ticket = textAt(made, 'ticket');
  expect(ticket.startsWith('openmind-move-1.')).toBe(true);
  expect(textAt(made, 'ends_at')).toEqual(expect.any(String));
  expect(ticketParts(ticket).from).toBe(owner.origin);

  const before: unknown = await owner.get('/api/v1/moves');
  expect(at(before, ['state'])).toBe('open');
  expect(at(before, ['made_by'])).toBe(person);
  expect(at(before, ['taken_by'])).toBeNull();

  const claim = randomBytes(32).toString('base64url');
  const claimHash = createHash('sha256').update(claim).digest('base64url');

  const wrongTake = await movePost('take', null, {
    take: 'not-the-take',
    origin: NEW,
    claim_hash: claimHash,
  });
  expect(wrongTake.status).toBe(404);
  await refused(wrongTake, 'not_found');

  const beforeTaken = performance.timeOrigin + performance.now();
  const taken = await movePost('take', null, {
    take: takeOf(ticket),
    origin: NEW,
    claim_hash: claimHash,
  });
  expect(taken.status).toBe(200);
  const takenBody: unknown = await taken.json();
  expect(openRoot(ticket, textAt(takenBody, 'sealed_root')).equals(ROOT)).toBe(true);

  await expect
    .poll(() => mailSince(beforeTaken, '.txt'), { timeout: 20_000, interval: 250 })
    .toContain(NEW);

  const wrongState = await moveGet('state', 'not-the-claim');
  expect(wrongState.status).toBe(404);
  await refused(wrongState, 'not_found');

  const firstState = await moveState(claim);
  expect(at(firstState, ['state'])).toBe('taken');
  expect(at(firstState, ['taken_by'])).toBe(NEW);
  expect(at(firstState, ['taken_at'])).toEqual(expect.any(String));
  expect(at(firstState, ['ends_at'])).toEqual(expect.any(String));
  expect(at(await owner.get('/api/v1/moves'), ['taken_by'])).toBe(NEW);

  const names: unknown = await (await moveGet('names', claim)).json();
  expect(at(names, ['cursor'])).toBeNull();
  expect(at(names, ['items', 1])).toBeUndefined();
  const object = at(names, ['items', 0]);
  const objectName = textAt(object, 'name');
  expect(objectName.endsWith('/0')).toBe(true);
  expect(numberAt(object, 'size_bytes')).toBe(picture.length);
  const etag = textAt(object, 'etag');
  const shown = await moveGet(`object?name=${encodeURIComponent(objectName)}`, claim);
  expect([shown.status, shown.headers.get('ETag')]).toEqual([200, etag]);
  expect(Buffer.from(await shown.arrayBuffer()).equals(picture)).toBe(true);
  const hidden = await moveGet('object?name=upkeep%2Fdoor%2Fnot-listed', claim);
  expect(hidden.status).toBe(404);

  const reached = pauseStripe();
  const slow = owner.post('/api/v1/card-accounts/connect', {
    merchant_id: merchant,
    secret_key: STRIPE_SECRET,
    public_key: STRIPE_PUBLIC,
  });
  const firstNumber = randomBytes(16).toString('hex');
  try {
    await reached;
    const asked = await movePost('stop-work', claim, { number: firstNumber });
    expect(asked.status).toBe(200);
    const stoppedBody: unknown = await asked.json();
    expect(at(stoppedBody, ['number'])).toBe(firstNumber);
    expect(at(stoppedBody, ['stopped_at'])).toBeNull();

    const stopping = await moveState(claim);
    expect(at(stopping, ['state'])).toBe('stopping');

    const blocked = await server.fetch('/api/v1/me', {
      headers: { cookie: owner.cookie(), Origin: ELSEWHERE },
    });
    expect([
      blocked.status,
      blocked.headers.get('Retry-After'),
      blocked.headers.get('Access-Control-Allow-Origin'),
      blocked.headers.get('Access-Control-Allow-Credentials'),
    ]).toEqual([503, '60', ELSEWHERE, 'true']);
    await refused(blocked, 'moving');
    expect((await server.fetch('/api/health')).status).toBe(200);
  } finally {
    releaseStripe();
  }

  const connected: unknown = await slow;
  expect(at(connected, ['state'])).toBe('connecting');
  expect(at(connected, ['money'])).toBe('test');

  const stopped = await waitForState(claim, 'stopped');
  expect(textAt(stopped, 'stop', 'stopped_at')).toEqual(expect.any(String));
  const stillBlocked = await server.fetch('/api/v1/me', {
    headers: { cookie: owner.cookie(), Origin: ELSEWHERE },
  });
  expect(stillBlocked.status).toBe(503);
  expect(stillBlocked.headers.get('Retry-After')).toBe('60');
  await refused(stillBlocked, 'moving');

  const kept = await server.fetch(`/u/${stopToken(person)}`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body: 'List-Unsubscribe=One-Click',
  });
  expect(kept.status).toBe(200);

  const letGo = await movePost('let-go', claim, { number: firstNumber });
  expect(letGo.status).toBe(200);
  expect(await letGo.json()).toEqual({});
  await expect
    .poll(async () => at(await owner.get('/api/v1/me/consents'), ['marketing_email']), {
      timeout: 30_000,
    })
    .toBe('refused');
  // What the slow request did is there too.
  const cards: unknown = await owner.get('/api/v1/card-accounts');
  expect(textAt(cards, 'items', 0, 'account', 'connection_id')).toEqual(expect.any(String));
  expect(textAt(await owner.get('/api/v1/me'), 'person_id')).toBe(person);
  expect(at(await moveState(claim), ['state'])).toBe('taken');

  const oldNumber = await movePost('stop-work', claim, { number: firstNumber });
  expect(oldNumber.status).toBe(409);
  await refused(oldNumber, 'wrong_moment', 'stop_ended');

  const secondNumber = randomBytes(16).toString('hex');
  const secondStop = await movePost('stop-work', claim, { number: secondNumber });
  expect(secondStop.status).toBe(200);
  const secondStopBody: unknown = await secondStop.json();
  const repeatStop = await movePost('stop-work', claim, { number: secondNumber });
  expect(repeatStop.status).toBe(200);
  const repeated: unknown = await repeatStop.json();
  expect(at(repeated, ['number'])).toBe(secondNumber);
  expect(at(repeated, ['until'])).toBe(at(secondStopBody, ['until']));
  const stoppedAgain = await waitForState(claim, 'stopped');
  const stoppedAt = textAt(stoppedAgain, 'stop', 'stopped_at');

  const backupAsked = await movePost('backup', claim, {});
  expect(backupAsked.status).toBe(202);
  expect(at(await backupAsked.json(), ['asked_at'])).toEqual(expect.any(String));
  const backupId = await waitForBackup(claim, stoppedAt);

  const given = await movePost('give-over', claim, { number: secondNumber, backup_id: backupId });
  expect(given.status).toBe(200);
  const givenBody: unknown = await given.json();
  expect(at(givenBody, ['noes'])).toEqual([]);
  const again = await movePost('give-over', claim, { number: secondNumber, backup_id: backupId });
  expect(again.status).toBe(200);
  expect(await again.json()).toEqual(givenBody);
  const moved = await moveState(claim);
  expect(at(moved, ['state'])).toBe('moved');
  expect(at(moved, ['taken_by'])).toBe(NEW);
  expect(at(moved, ['ends_at'])).toBeNull();

  const live = await movePost('live', claim, {});
  expect([live.status, await live.json()]).toEqual([200, {}]);
  expect(at(await moveState(claim), ['heard_live'])).toBe(true);

  const path = '/api/v1/public/feeds/show';
  const query = 'feed_id=feed_00000000010000000000000000';
  const nowMs = Math.floor(performance.timeOrigin + performance.now());
  const stale = passedMark(VISITOR, 1, nowMs - 10 * 60_000, { method: 'GET', path });
  const listed = await server.fetch(`${path}?${query}`, {
    headers: {
      cookie: `${owner.cookie()}; __Host-openmind-site-example=visitor`,
      'CF-Connecting-IP': VISITOR,
      'Openmind-Passed-On': stale,
    },
  });
  expect([listed.status, listed.headers.get('X-New-Side')]).toEqual([200, 'yes']);
  expect(listed.headers.get('Access-Control-Allow-Origin')).toBe('*');
  expect(await listed.json()).toEqual({ served: 'new', path, search: `?${query}` });
  const first = forwardedAt(0);
  expect(first.url).toBe(`${NEW}${path}?${query}`);
  expect(first.headers.get('Cookie')).toBe('__Host-openmind-site-example=visitor');
  expect(verifyPassed(headerOf(first.headers, 'Openmind-Passed-On'), 'GET', path)).toEqual({
    network: VISITOR,
    times: 1,
  });

  const good = passedMark('198.51.100.99', 1, nowMs - 1_000, { method: 'GET', path });
  const passed = await server.fetch(`${path}?${query}`, {
    headers: { 'Openmind-Passed-On': good, 'CF-Connecting-IP': VISITOR },
  });
  expect(passed.status).toBe(200);
  const second = forwardedAt(1);
  expect(verifyPassed(headerOf(second.headers, 'Openmind-Passed-On'), 'GET', path)).toEqual({
    network: '198.51.100.99',
    times: 2,
  });

  const tooMany = passedMark('198.51.100.99', 3, nowMs - 1_000, { method: 'GET', path });
  const refusedList = await server.fetch(`${path}?${query}`, {
    headers: { 'Openmind-Passed-On': tooMany },
  });
  expect(refusedList.status).toBe(410);
  const refusedBody: unknown = await refusedList.json();
  expect(at(refusedBody, ['code'])).toBe('moved');
  expect(at(refusedBody, ['params', 'address'])).toBe(NEW);

  const rest = await server.fetch('/api/v1/me', {
    headers: { cookie: owner.cookie(), Origin: ELSEWHERE },
  });
  expect([
    rest.status,
    rest.headers.get('Access-Control-Allow-Origin'),
    rest.headers.get('Access-Control-Allow-Credentials'),
  ]).toEqual([410, ELSEWHERE, 'true']);
  const restBody: unknown = await rest.json();
  expect(at(restBody, ['code'])).toBe('moved');
  expect(at(restBody, ['params', 'address'])).toBe(NEW);
  expect((await server.fetch('/api/health')).status).toBe(200);

  const beforeAlarm = {
    stripes: stripeCalls,
    passes: forwarded.length,
    newest: at(await moveState(claim), ['newest_backup']),
  };
  await setTimeout(1_500);
  expect({
    stripes: stripeCalls,
    passes: forwarded.length,
    newest: at(await moveState(claim), ['newest_backup']),
  }).toEqual(beforeAlarm);
}, 120_000);
