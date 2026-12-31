import { createDecipheriv, createHash, createHmac, hkdfSync, randomBytes } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { setTimeout } from 'node:timers/promises';
import { createTestHarness } from 'wrangler';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { built, ROOT_SECRET } from './server.ts';
import {
  at,
  codeInMail,
  mailSince,
  openStudio,
  textAt,
  type Owner,
  type Reachable,
} from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const OLD_NAME = 'openmind-old';
const NEW_NAME = 'openmind-new';
const OLD = 'https://studio.example';
const NEW = 'https://new.example.com';
const VISITOR = '203.0.113.7';
const KEY = 'K'.repeat(43);
const ROOT = Buffer.from(ROOT_SECRET, 'base64url');

interface Files {
  put(name: string, value: string): Promise<unknown>;
}

interface Env extends Record<string, unknown> {
  readonly FILES: Files;
}

const configs = () => ({
  workers: [
    { config: { ...built(CONFIG), name: OLD_NAME } },
    {
      config: {
        ...built(CONFIG),
        name: NEW_NAME,
        r2_buckets: [{ binding: 'FILES', bucket_name: 'openmind-files-new' }],
      },
    },
  ],
});

const harness = createTestHarness(configs());
const realFetch = globalThis.fetch.bind(globalThis);
let giveOvers = 0;

function urlOf(input: string | URL | Request): URL {
  if (typeof input === 'string') {
    return new URL(input);
  }
  if (input instanceof URL) {
    return input;
  }
  return new URL(input.url);
}

interface HeaderOwner {
  entries(): Iterable<[string, string]>;
}

interface RequestLike {
  readonly url: string;
  readonly method: string;
  readonly headers: HeaderOwner;
  readonly body: unknown;
  clone(): { arrayBuffer(): Promise<ArrayBuffer> };
}

function isHeaderOwner(value: unknown): value is HeaderOwner {
  return (
    typeof value === 'object' &&
    value !== null &&
    'entries' in value &&
    typeof value.entries === 'function'
  );
}

function isRequestLike(input: unknown): input is RequestLike {
  if (typeof input !== 'object' || input === null) {
    return false;
  }
  if (!('url' in input) || !('method' in input) || !('clone' in input) || !('headers' in input)) {
    return false;
  }
  return (
    typeof input.url === 'string' &&
    typeof input.method === 'string' &&
    typeof input.clone === 'function' &&
    isHeaderOwner(input.headers)
  );
}

function entriesOf(headers: unknown): Record<string, string> {
  if (isHeaderOwner(headers)) {
    return Object.fromEntries(headers.entries());
  }
  if (typeof headers === 'object' && headers !== null) {
    const out: Record<string, string> = {};
    for (const [name, value] of Object.entries(headers)) {
      if (typeof value === 'string') {
        out[name] = value;
      }
    }
    return out;
  }
  return {};
}

async function bodyOf(
  input: string | URL | Request,
  init: RequestInit | undefined,
  method: string,
): Promise<string | ArrayBuffer | undefined> {
  if (method === 'GET' || method === 'HEAD') {
    return undefined;
  }
  if (isRequestLike(input)) {
    return await input.clone().arrayBuffer();
  }
  const body = init?.body;
  if (body === undefined || body === null) {
    return undefined;
  }
  if (typeof body === 'string') {
    return body;
  }
  return await new Response(body).arrayBuffer();
}

async function routeTo(
  name: string,
  input: string | URL | Request,
  init?: RequestInit,
): Promise<Response> {
  const url = urlOf(input);
  const method = isRequestLike(input) ? input.method : (init?.method ?? 'GET');
  const headers = isRequestLike(input) ? entriesOf(input.headers) : entriesOf(init?.headers);
  const body = await bodyOf(input, init, method);
  const answer = await harness.getWorker(name).fetch(url.href, {
    method,
    headers,
    ...(body === undefined ? {} : { body }),
  });
  const status = answer.status;
  const out = entriesOf(answer.headers);
  if (status === 204 || status === 304) {
    return new Response(null, { status, headers: out });
  }
  return new Response(await answer.arrayBuffer(), { status, headers: out });
}

globalThis.fetch = async (input: string | URL | Request, init?: RequestInit): Promise<Response> => {
  const url = urlOf(input);
  if (url.origin === OLD && url.pathname === '/api/move/give-over') {
    giveOvers += 1;
    if (giveOvers === 1) {
      // The old side gives over, and its answer is slow and then lost.
      await setTimeout(500);
      await routeTo(OLD_NAME, input, init);
      await setTimeout(500);
      return new Response('lost', { status: 503 });
    }
    if (giveOvers === 2) {
      await setTimeout(1_000);
      return await routeTo(OLD_NAME, input, init);
    }
  }
  if (url.origin === OLD) {
    return await routeTo(OLD_NAME, input, init);
  }
  if (url.origin === NEW) {
    return await routeTo(NEW_NAME, input, init);
  }
  return await realFetch(input, init);
};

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

function rootOf(ticket: string, sealed: string): Buffer {
  const { from, secret } = ticketParts(ticket);
  const key = derive(secret, 'openmind move', 'root key');
  const prefix = 'openmind-move-1.';
  const body = sealed.startsWith(prefix) ? sealed.slice(prefix.length) : sealed;
  const whole = Buffer.from(body, 'base64url');
  const nonce = whole.subarray(0, 12);
  const tag = whole.subarray(whole.length - 16);
  const hidden = whole.subarray(12, whole.length - 16);
  const decipher = createDecipheriv('chacha20-poly1305', key, nonce, { authTagLength: 16 });
  decipher.setAAD(Buffer.from(`openmind-move-1\n${from}`), { plaintextLength: 32 });
  decipher.setAuthTag(tag);
  return Buffer.concat([decipher.update(hidden), decipher.final()]);
}

function passedMark(method: string, path: string): string {
  const now = Math.floor(performance.timeOrigin + performance.now());
  const key = derive(ROOT, 'openmind', 'passed on', 64);
  const hidden = `openmind-passed-1\n${VISITOR}\n1\n${method}\n${path}\n${now}`;
  const mac = createHmac('sha256', key).update(hidden).digest('base64url');
  return `openmind-passed-1.${Buffer.from(VISITOR).toString('base64url')}.1.${now}.${mac}`;
}

const hashOf = (key: string) => createHash('sha256').update(key).digest('base64url');

async function door(method: 'GET' | 'POST', path: string, body?: object) {
  const headers: Record<string, string> = { Authorization: `Bearer ${KEY}` };
  if (body !== undefined) {
    headers['Content-Type'] = 'application/json';
  }
  return await harness.getWorker(NEW_NAME).fetch(`${NEW}/api/upkeep/move/${path}`, {
    method,
    headers,
    ...(body === undefined ? {} : { body: JSON.stringify(body) }),
  });
}

async function beginAndRehearse(
  oldOwner: Owner,
  picture: Buffer,
): Promise<{ feed: string; claim: string; code: string }> {
  const image = await harness
    .getWorker(OLD_NAME)
    .fetch(`${OLD}/api/v1/marketing/media/file?title=Light`, {
      method: 'POST',
      headers: { cookie: oldOwner.cookie(), Origin: OLD },
      body: new Uint8Array(picture),
    });
  expect(image.status).toBe(200);
  const uploaded: unknown = await image.json();
  const media_id = textAt(uploaded, 'media_id');
  const marketing = (path: string, input: object) =>
    oldOwner.post(`/api/v1/marketing/${path}`, input);
  await marketing('media/change', {
    media_id,
    title: 'Light',
    alt_text: 'A room',
    people: 'nobody',
    version: 1,
  });
  const channel = await marketing('channels/create', { network: 'instagram', name: 'Harbour' });
  const channel_id = textAt(channel, 'channel_id');
  const body = { text: 'Good morning', media: [media_id] };
  const made = await marketing('posts/create', {
    channel_ids: [channel_id],
    kind: 'image',
    body,
  });
  const post_id = textAt(made, 'items', 0, 'post_id');
  const posting_times = [{ weekday: 'monday', time: '09:00' }];
  await marketing('channels/set-posting-times', { channel_id, posting_times, version: 1 });
  await marketing('posts/approve', { post_id, when: { type: 'next_free_time' }, version: 1 });
  await marketing('posts/mark-posted', { post_id, version: 2 });
  const feed = textAt(
    await marketing('feeds/create', { channel_id, name: 'Home page', most: 6, layout: 'grid' }),
    'feed_id',
  );

  const details = { given_name: 'Zoë', family_name: 'Test' };
  const person_id = textAt(await oldOwner.post('/api/v1/people/create', { details }), 'person_id');
  await oldOwner.post('/api/v1/people/contacts/add', {
    person_id,
    address: { type: 'email', email: 'zoe@example.com' },
  });

  const ticket = textAt(await oldOwner.post('/api/v1/moves/ticket', {}), 'ticket');
  const claim = randomBytes(32).toString('base64url');
  const claim_hash = createHash('sha256').update(claim).digest('base64url');
  const taken = await harness.getWorker(OLD_NAME).fetch(`${OLD}/api/move/take`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ take: takeOf(ticket), origin: NEW, claim_hash }),
  });
  expect(taken.status).toBe(200);
  const takenBody: unknown = await taken.json();
  // The new side has the same root secret as the ticket carries, so it can open the claim.
  expect(rootOf(ticket, textAt(takenBody, 'sealed_root')).equals(ROOT)).toBe(true);

  const begun = await door('POST', 'begin', {
    from: OLD,
    address: NEW,
    claim,
  });
  expect(begun.status).toBe(200);
  expect(at(await begun.json(), ['state'])).toBe('ready');

  const since = performance.timeOrigin + performance.now();
  const rehearsing = await door('POST', 'rehearse', {
    email_from: 'move@example.com',
  });
  expect(rehearsing.status).toBe(200);
  const codeSince = () => /emails arrive: (\d{6})/u.exec(mailSince(since, '.txt'))?.[1] ?? '';
  await expect.poll(codeSince, { timeout: 20_000 }).toMatch(/^\d{6}$/u);
  const code = codeSince();
  return { feed, claim, code };
}

async function waitForRehearsed(): Promise<unknown> {
  let shown: unknown = null;
  await expect
    .poll(
      async () => {
        const response = await door('GET', 'standing');
        expect(response.status).toBe(200);
        shown = await response.json();
        return at(shown, ['state']);
      },
      { timeout: 90_000, interval: 500 },
    )
    .toBe('rehearsed');
  return shown;
}

async function waitForStarted(): Promise<void> {
  await expect
    .poll(
      async () => {
        const response = await door('GET', 'standing');
        return response.status === 404 ? 'started' : at(await response.json(), ['state']);
      },
      { timeout: 120_000, interval: 500 },
    )
    .toBe('started');
}

async function waitForHeardLive(claim: string): Promise<void> {
  await expect
    .poll(
      async () => {
        const response = await harness.getWorker(OLD_NAME).fetch(`${OLD}/api/move/state`, {
          headers: { Authorization: `Bearer ${claim}` },
        });
        expect(response.status).toBe(200);
        return at(await response.json(), ['heard_live']);
      },
      { timeout: 60_000, interval: 500 },
    )
    .toBe(true);
}

async function postAtNew(path: string, input: object): Promise<unknown> {
  const response = await harness.getWorker(NEW_NAME).fetch(`${NEW}/api/v1${path}`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      'Idempotency-Key': randomBytes(16).toString('hex'),
    },
    body: JSON.stringify(input),
  });
  expect(response.status).toBe(200);
  return await response.json();
}

/** With the authenticator app that was set up on the old side. */
async function signInAtNew(owner: Owner): Promise<string> {
  const since = performance.timeOrigin + performance.now();
  const begun = await postAtNew('/auth/email/start', { email: 'ana@example.com', language: 'en' });
  const code = await codeInMail(since, `Type it only at ${new URL(NEW).host}.`);
  const second = await postAtNew('/auth/email/finish', {
    challenge_id: textAt(begun, 'challenge_id'),
    code,
    client: 'ios',
  });
  const done = await postAtNew('/auth/second-step/finish', {
    challenge_id: textAt(second, 'challenge_id'),
    proof: { type: 'authenticator', code: owner.nextCode() },
    client: 'ios',
  });
  return textAt(done, 'token');
}

async function seesPictureAndClient(token: string, picture: Buffer): Promise<void> {
  const auth = { Authorization: `Bearer ${token}` };
  const worker = harness.getWorker(NEW_NAME);
  const me = await worker.fetch(`${NEW}/api/v1/me`, { headers: auth });
  expect(me.status).toBe(200);
  expect(at(await me.json(), ['given_name'])).toBe('Ana');
  const people = await worker.fetch(`${NEW}/api/v1/people`, { headers: auth });
  expect(people.status).toBe(200);
  expect(JSON.stringify(await people.json())).toContain('Zoë');
  const media = await worker.fetch(`${NEW}/api/v1/marketing/media`, { headers: auth });
  expect(media.status).toBe(200);
  const list: unknown = await media.json();
  expect(at(list, ['items', 0, 'title'])).toBe('Light');
  const address = textAt(list, 'items', 0, 'address');
  const shown = await worker.fetch(`${NEW}${address}`, { headers: auth });
  expect(shown.status).toBe(200);
  expect(Buffer.from(await shown.arrayBuffer()).equals(picture)).toBe(true);
}

async function publicListComesFromNew(feed: string, picture: Buffer): Promise<void> {
  const path = '/api/v1/public/feeds/show';
  const response = await harness.getWorker(OLD_NAME).fetch(`${OLD}${path}?feed_id=${feed}`, {
    headers: {
      'Openmind-Passed-On': passedMark('GET', path),
      'CF-Connecting-IP': VISITOR,
    },
  });
  expect(response.status).toBe(200);
  const shown: unknown = await response.json();
  expect(textAt(shown, 'items', 0, 'text')).toBe('Good morning');
  const address = textAt(shown, 'items', 0, 'picture');
  expect(address.startsWith(NEW)).toBe(true);
  const pictureResponse = await globalThis.fetch(address);
  expect(pictureResponse.status).toBe(200);
  expect(Buffer.from(await pictureResponse.arrayBuffer()).equals(picture)).toBe(true);
}

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  await harness.listen();
  const env = await harness.getWorker<Env>(NEW_NAME).getEnv();
  await env.FILES.put(`upkeep/door/${hashOf(KEY)}`, 'open');
});

afterAll(async () => {
  globalThis.fetch = realFetch;
  await harness.close();
});

it('moves a studio to a second instance in the same harness, tells the old side, and serves its people from there', {
  timeout: 120_000,
}, async () => {
  const oldReachable: Reachable = {
    listen: () => Promise.resolve({ url: new URL(OLD) }),
    fetch: async (path, asked) => await harness.getWorker(OLD_NAME).fetch(`${OLD}${path}`, asked),
  };
  const oldOwner = await openStudio(oldReachable);
  const picture = longPicture();
  const { feed, claim, code } = await beginAndRehearse(oldOwner, picture);

  const rehearsed = await waitForRehearsed();
  expect(at(rehearsed, ['report', 'is_equal'])).toBe(true);

  const go = await door('POST', 'go', { email_code: code });
  expect(go.status).toBe(200);
  expect(at(await go.json(), ['state'])).toBe('going');

  await waitForStarted();
  expect(giveOvers).toBeGreaterThanOrEqual(2);
  await waitForHeardLive(claim);
  await publicListComesFromNew(feed, picture);
  const token = await signInAtNew(oldOwner);
  await seesPictureAndClient(token, picture);
});
