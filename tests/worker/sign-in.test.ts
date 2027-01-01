import { readFile } from 'node:fs/promises';
import { mkdirSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { serve, SETUP_CODE } from './server.ts';
import { codeInMail, codeNow } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let origin = '';
beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  origin = (await server.listen()).url.origin;
});
afterAll(() => server.close());

let presses = 0;
const post = (path: string, body: object, headers: Record<string, string> = {}) => {
  presses += 1;
  return server.fetch(`/api/v1${path}`, {
    method: 'POST',
    headers: {
      'Idempotency-Key': `press-number-${String(presses).padStart(5, '0')}`,
      ...headers,
    },
    body: JSON.stringify(body),
  });
};
const owner = {
  given_name: 'Ana',
  family_name: 'Diaz',
  email: 'ana@example.com',
};
const setUp = {
  code: SETUP_CODE,
  owner,
  company_name: 'Harbour Yoga',
  studio_name: null,
  studio_style: 'classes',
  language: 'en',
  time_zone: 'America/New_York',
  currency: 'USD',
};

it('sets a studio up, and signs its owner in with a cookie that only its own pages can use', async () => {
  const done = await post('/set-up', setUp);
  expect(done.status).toBe(200);
  const cookie = done.headers.get('Set-Cookie') ?? '';
  expect(cookie).toMatch(
    /^__Host-openmind=[\w-]{43}; Path=\/; Secure; HttpOnly; SameSite=Lax; Max-Age=\d+$/,
  );
  const own = { Cookie: cookie.split(';')[0] ?? '' };
  const me = await server.fetch('/api/v1/me', { headers: own });
  expect(await me.json()).toMatchObject({
    given_name: 'Ana',
    roles: [],
    needs_second_factor: true,
  });

  const rename = { given_name: 'Anna', family_name: '' };
  expect((await post('/me/update', rename, own)).status).toBe(403);
  // On a page of another address the cookie stands for nobody.
  const elsewhere = { ...own, Origin: 'https://elsewhere.example' };
  expect((await post('/me/update', rename, elsewhere)).status).toBe(401);
  expect((await post('/me/update', rename, { ...own, Origin: origin })).status).toBe(200);

  const early = await server.fetch(`${pictures}?title=Morning%20light`, {
    method: 'POST',
    headers: { ...own, Origin: origin },
    body: new Uint8Array(longPicture()),
  });
  expect(early.status).toBe(403);
  await addsAnApp(own);
  await keepsPictures(own);
  await keepsClips(own);

  const out = await post('/auth/sign-out', {}, { ...own, Origin: origin });
  expect(out.headers.get('Set-Cookie')).toContain('Max-Age=0');
  expect((await server.fetch('/api/v1/me', { headers: own })).status).toBe(401);
});

const pictures = '/api/v1/marketing/media/file';

/** What the owner's authenticator app holds. */
let inApp = '';

/** The same cookie counts for more once the app has shown a code. */
async function addsAnApp(own: { Cookie: string }): Promise<void> {
  const from = { ...own, Origin: origin };
  inApp = await textOf(await post('/auth/authenticator/start', {}, from), 'secret');
  const confirmed = await post('/auth/authenticator/confirm', { code: codeNow(inApp) }, from);
  expect(confirmed.status).toBe(200);
  const me = await server.fetch('/api/v1/me', { headers: own });
  expect(await me.json()).toMatchObject({
    roles: [{ role: { type: 'named', role: 'owner' } }],
    needs_second_factor: false,
  });
}

async function keepsPictures(own: { Cookie: string }): Promise<void> {
  const send = (body: Buffer, from: Record<string, string>) =>
    server.fetch(`${pictures}?title=Morning%20light`, {
      method: 'POST',
      headers: { ...own, ...from },
      body: new Uint8Array(body),
    });
  const picture = longPicture();
  expect((await send(picture, {})).status).toBe(403);
  expect((await send(Buffer.alloc(11 * 1024 * 1024), { Origin: origin })).status).toBe(413);
  const sent = await send(picture, { Origin: origin });
  expect(sent.status).toBe(200);
  const address = await textOf(sent, 'address');

  const shown = await server.fetch(address, { headers: own });
  expect(shown.headers.get('Content-Type')).toBe('image/png');
  expect(shown.headers.get('X-Content-Type-Options')).toBe('nosniff');
  expect(shown.headers.get('Content-Security-Policy')).toBe("default-src 'none'; sandbox");
  expect(Buffer.from(await shown.arrayBuffer()).equals(picture)).toBe(true);
  expect((await server.fetch(address)).status).toBe(401);
}

async function keepsClips(own: { Cookie: string }): Promise<void> {
  const clip = await readFile('crates/testkit/files/clip.mp4');
  const from = { ...own, Origin: origin };
  const started = await post(
    '/marketing/media/clips/start',
    { title: 'Grey', bytes: clip.length },
    from,
  );
  const upload = await textOf(started, 'upload_id');
  const clips = '/api/v1/marketing/media/clips';
  const send = (address: string, body: Uint8Array<ArrayBuffer>) =>
    server.fetch(`${clips}/${address}`, { method: 'POST', headers: from, body });
  const none = new Uint8Array();
  expect((await send(`finish?upload_id=${upload}`, none)).status).toBe(409);
  expect((await send(`part?upload_id=${upload}&number=0`, new Uint8Array(clip))).status).toBe(200);
  const finished = await send(`finish?upload_id=${upload}`, none);
  expect(finished.status).toBe(200);
  const address = await textOf(finished, 'address');

  const whole = await server.fetch(address, { headers: own });
  expect(whole.headers.get('Content-Type')).toBe('video/mp4');
  expect((await whole.arrayBuffer()).byteLength).toBe(clip.length);
  const piece = await server.fetch(address, { headers: { ...own, Range: 'bytes=4-7' } });
  expect(piece.status).toBe(206);
  expect(piece.headers.get('Content-Range')).toBe(`bytes 4-7/${clip.length}`);
  expect(await piece.text()).toBe('ftyp');
  const beyond = await server.fetch(address, { headers: { ...own, Range: 'bytes=99999-' } });
  expect(beyond.status).toBe(416);
}

async function textOf(response: { json(): Promise<unknown> }, field: string): Promise<string> {
  const body = await response.json();
  const value: unknown = body instanceof Object ? Reflect.get(body, field) : undefined;
  if (typeof value !== 'string') {
    throw new Error(`the answer has no ${field}`);
  }
  return value;
}

it('sends the code by email, and with the app it signs in on a phone', async () => {
  const since = performance.timeOrigin + performance.now();
  const started = await post('/auth/email/start', {
    email: 'ana@example.com',
    language: 'es',
  });
  const challenge_id = await textOf(started, 'challenge_id');
  const code = await codeInMail(since, 'Tu código para Harbour Yoga');
  const done = await post('/auth/email/finish', {
    challenge_id,
    code,
    client: 'ios',
  });
  const second = await post('/auth/second-step/finish', {
    challenge_id: await textOf(done, 'challenge_id'),
    // The one of now is used up.
    proof: { type: 'authenticator', code: codeNow(inApp, 1) },
    client: 'ios',
  });
  const token = await textOf(second, 'token');
  expect(second.headers.get('Set-Cookie')).toBeNull();
  const me = await server.fetch('/api/v1/me', {
    headers: { Authorization: `Bearer ${token}` },
  });
  expect(me.status).toBe(200);
});

it('signs in with a password, which is hashed inside the studio itself', async () => {
  const since = performance.timeOrigin + performance.now();
  const email = 'bea@example.com';
  const started = await post('/auth/email/start', { email, language: 'en' });
  const challenge_id = await textOf(started, 'challenge_id');
  const code = await codeInMail(since, `Type it only at ${origin}.`);
  const done = await post('/auth/email/finish', {
    challenge_id,
    code,
    client: 'ios',
  });
  const token = await textOf(done, 'token');
  const password = 'three blue teapots';
  const bearer = { Authorization: `Bearer ${token}` };
  expect((await post('/auth/password/set', { password }, bearer)).status).toBe(200);
  const wrong = { email, password: 'three red teapots', client: 'web' };
  expect((await post('/auth/password/sign-in', wrong)).status).toBe(422);
  const right = await post('/auth/password/sign-in', { ...wrong, password });
  expect(await right.json()).toMatchObject({ type: 'signed_in', token: null });
  expect(right.headers.get('Set-Cookie')).toContain('__Host-openmind=');
});

it('sends a person who comes back with a form on to our own page', async () => {
  const back = await server.fetch('/api/v1/auth/outside/return', {
    method: 'POST',
    redirect: 'manual',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body: 'state=cha_1&code=a%2Fb&user=private',
  });
  expect(back.status).toBe(303);
  expect(back.headers.get('Location')).toBe(`${origin}/sign-in/return#state=cha_1&code=a%2Fb`);
});

it('counts the codes for an address by network, so that one network does not stop another', async () => {
  const ask = (network: string) =>
    post(
      '/auth/email/start',
      { email: 'cleo@example.com', language: 'en' },
      { 'CF-Connecting-IP': network },
    );
  for (let asked = 0; asked < 5; asked += 1) {
    expect((await ask('192.0.2.31')).status).toBe(200);
  }
  expect((await ask('192.0.2.31')).status).toBe(429);
  expect((await ask('192.0.2.32')).status).toBe(200);
});

it('stops a network that tries too often', async () => {
  const from = { 'CF-Connecting-IP': '192.0.2.7' };
  // More than twice the limit, because a new minute can begin in the middle.
  const tries = Array.from({ length: 70 }, () => post('/auth/email/finish', {}, from));
  const statuses = (await Promise.all(tries)).map(({ status }) => status);
  expect(new Set(statuses)).toEqual(new Set([400, 429]));
});
