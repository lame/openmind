import { mkdirSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { mailSince, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
const WEBSITE = 'https://www.example.com';
const ELSEWHERE = 'https://elsewhere.example';
let siteId = '';
let cookie = '';

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  const owner = await openStudio(server);
  cookie = owner.cookie();
  const site = await owner.post('/api/v1/sites/create', {
    name: 'Our website',
    origins: [WEBSITE],
    allows: { sign_in: true, payment: false },
  });
  siteId = textAt(site, 'site_id');
});
afterAll(() => server.close());

let presses = 0;
/** What a page at that address sends. */
function call(from: string, path: string, input?: object, more: Record<string, string> = {}) {
  presses += 1;
  const headers = { Origin: from, ...more };
  if (input === undefined) {
    return server.fetch(path, { headers });
  }
  const key = `a-press-on-the-website-${String(presses)}`;
  return server.fetch(path, {
    method: 'POST',
    headers: { ...headers, 'Idempotency-Key': key },
    body: JSON.stringify(input),
  });
}
const session = '/api/v1/sites/session';
type Response = Awaited<ReturnType<typeof call>>;
const reads = ({ headers }: Response) => [
  headers.get('Access-Control-Allow-Origin'),
  headers.get('Access-Control-Allow-Credentials'),
];

/** Asks for a code, and finds it in the email. */
async function askForCode(email: string): Promise<{ challenge_id: string; code: string }> {
  const since = performance.timeOrigin + performance.now();
  const started = await call(WEBSITE, `${session}/start`, { email });
  expect(started.status).toBe(200);
  const mail = await expect
    .poll(() => mailSince(since, '.txt', 'www.example.com'), { timeout: 10_000 })
    .not.toBe('')
    .then(() => mailSince(since, '.txt', 'www.example.com'));
  const code = /\b\d{4} ?\d{4}\b/.exec(mail)?.[0] ?? '';
  return { challenge_id: textAt(await started.json(), 'challenge_id'), code };
}

it('signs a visitor in on a listed website, whose page alone may read that', async () => {
  const typed = { type: 'code', ...(await askForCode('bea@example.com')) };
  const finished = await call(WEBSITE, `${session}/finish`, typed);
  expect(reads(finished)).toEqual([WEBSITE, 'true']);
  expect(finished.headers.get('Vary')).toContain('Origin');
  // The tests' own address is not under the website's name, so no cookie would come back.
  expect(finished.headers.get('Set-Cookie')).toBeNull();
  const done: unknown = await finished.json();
  expect(done).toMatchObject({ type: 'signed_in', renews: false, new_here: true });
  const signedIn = { Authorization: `Bearer ${textAt(done, 'token')}` };

  const who = await call(WEBSITE, `${session}/who`, undefined, signedIn);
  expect([who.status, ...reads(who)]).toEqual([200, WEBSITE, null]);
  const passes = await call(WEBSITE, '/api/v1/me/passes', undefined, signedIn);
  expect(passes.status).toBe(200);
  const flags = await call(WEBSITE, '/api/v1/flags/evaluate', undefined, signedIn);
  expect([flags.status, ...reads(flags)]).toEqual([200, WEBSITE, null]);
  const forAnyone = await call(ELSEWHERE, '/api/v1/flags/evaluate?visitor=v');
  expect([forAnyone.status, ...reads(forAnyone)]).toEqual([200, '*', null]);
  for (const from of [ELSEWHERE, 'null']) {
    const stolen = await call(from, '/api/v1/me/passes', undefined, signedIn);
    expect([stolen.status, ...reads(stolen)]).toEqual([401, null, null]);
  }
  const onOurs = await call(WEBSITE, '/api/v1/people', undefined, signedIn);
  expect([onOurs.status, ...reads(onOurs)]).toEqual([403, null, null]);

  const out = await call(WEBSITE, `${session}/end`, {}, signedIn);
  expect(out.status).toBe(200);
  const after = await call(WEBSITE, `${session}/who`, undefined, signedIn);
  expect(after.status).toBe(401);
});

it("gives the owner's cookie no power on a page of another address, listed or not", async () => {
  for (const from of [WEBSITE, ELSEWHERE, 'null']) {
    const people = await call(from, '/api/v1/people', undefined, { cookie });
    expect(await people.json()).toMatchObject({ code: 'on_our_pages_only' });
    expect(reads(people)).toEqual([null, null]);
    const name = { given_name: 'Eve', family_name: '' };
    const renamed = await call(from, '/api/v1/me/update', name, { cookie });
    expect(renamed.status).toBe(401);
    const removed = await call(from, '/api/v1/sites/remove', { site_id: siteId }, { cookie });
    expect(removed.status).toBe(403);
  }
});

it('answers what a browser asks first, by the same table', async () => {
  const asks = async (from: string, path: string, method: string, names: string) => {
    const answer = await server.fetch(path, {
      method: 'OPTIONS',
      headers: {
        Origin: from,
        'Access-Control-Request-Method': method,
        'Access-Control-Request-Headers': names,
      },
    });
    expect(answer.status).toBe(204);
    return reads(answer);
  };
  const named = 'authorization,content-type,idempotency-key';
  expect(await asks(WEBSITE, '/api/v1/bookings/create', 'POST', named)).toEqual([WEBSITE, null]);
  expect(await asks(WEBSITE, `${session}/renew`, 'POST', 'idempotency-key')).toEqual([
    WEBSITE,
    'true',
  ]);
  expect(await asks(WEBSITE, '/api/v1/schedule', 'GET', 'authorization')).toEqual([WEBSITE, null]);
  expect(await asks(ELSEWHERE, '/api/v1/bookings/create', 'POST', named)).toEqual([null, null]);
  expect(await asks(WEBSITE, '/api/v1/people/create', 'POST', named)).toEqual([null, null]);
  expect(await asks(WEBSITE, `${session}/allow`, 'POST', named)).toEqual([null, null]);
});

it('shows every page what everyone may see, and tells it whether it is listed', async () => {
  const instance = await call(ELSEWHERE, '/api/instance');
  expect([instance.status, ...reads(instance)]).toEqual([200, '*', null]);
  const here = await call(ELSEWHERE, '/api/v1/public/sites/here');
  expect(reads(here)).toEqual(['*', null]);
  expect(await here.json()).toMatchObject({ origin: ELSEWHERE, listed: false });
  const listed = await call(WEBSITE, '/api/v1/public/sites/here');
  expect(await listed.json()).toMatchObject({ site_id: siteId, listed: true });
  const start = await call(ELSEWHERE, `${session}/start`, { email: 'bea@example.com' });
  expect(await start.json()).toMatchObject({ code: 'origin_not_listed' });
  expect(reads(start)).toEqual([null, null]);
});

it('keeps the sign-in in a cookie where the website is under the same name as we are', async () => {
  // Past the part of the test server that gives every call its own address.
  const worker = server.getWorker();
  const at = async (path: string, input: object, more: Record<string, string> = {}) => {
    presses += 1;
    const key = `a-press-under-one-name-${String(presses)}`;
    return worker.fetch(`https://book.example.com${path}`, {
      method: 'POST',
      headers: { Origin: WEBSITE, 'Idempotency-Key': key, ...more },
      body: JSON.stringify(input),
    });
  };
  const typed = { type: 'code', ...(await askForCode('cleo@example.com')) };
  const finished = await at(`${session}/finish`, typed);
  expect(await finished.json()).toMatchObject({ type: 'signed_in', renews: true });
  const set = finished.headers.get('Set-Cookie') ?? '';
  expect(set).toMatch(
    /^__Host-openmind-site-sit_\w{26}=[\w.-]+; Path=\/; Secure; HttpOnly; SameSite=Lax; Max-Age=\d+$/,
  );
  const kept = { cookie: `other=1; ${set.split(';')[0] ?? ''}` };
  const renewed = await at(`${session}/renew`, {}, kept);
  expect([renewed.status, ...reads(renewed)]).toEqual([200, WEBSITE, 'true']);
  expect(renewed.headers.get('Set-Cookie')).not.toBe(set);
  const alone = await at('/api/v1/me/update', { given_name: 'Eve', family_name: '' }, kept);
  expect(alone.status, 'it opens nothing by itself').toBe(401);
  const out = await at(`${session}/end`, {}, kept);
  expect(out.headers.get('Set-Cookie')).toMatch(/^__Host-openmind-site-sit_\w{26}=; .*Max-Age=0$/);
  expect((await at(`${session}/renew`, {}, kept)).status).toBe(401);
});
