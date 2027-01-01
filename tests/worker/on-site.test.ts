import { mkdirSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { openFlagRules } from '../../web/src/elements/flags-server-v1.ts';
import { serve } from './server.ts';
import { codeInMail, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
const WEBSITE = 'https://www.example.com';
const ELSEWHERE = 'https://elsewhere.example';
let siteId = '';
let cookie = '';
let ourOrigin = '';
let pulledAt = '';
let owner: Awaited<ReturnType<typeof openStudio>>;

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  owner = await openStudio(server);
  cookie = owner.cookie();
  ourOrigin = owner.origin;
  const site = await owner.post('/api/v1/sites/create', {
    name: 'Our website',
    origins: [WEBSITE],
    allows: { sign_in: true, payment: false },
  });
  siteId = textAt(site, 'site_id');
  const flag = { key: 'help', name: 'Help', purpose: 'kill_switch', value_kind: 'switch' };
  await owner.post('/api/v1/flags/create', { ...flag, for_sites: true });
  const live = { key: 'help', environment: 'live' };
  const on = { ...live, steps: [{ type: 'turn_on' }], version: 1, flag_version: 1 };
  await owner.post('/api/v1/flags/set', on);
  const trigger = await owner.post('/api/v1/flags/triggers/create', { ...live, turns_on: false });
  pulledAt = new URL(textAt(trigger, 'address')).pathname;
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
  const code = await codeInMail(since, 'www.example.com');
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

it('sends the payment box only for the websites that may take payment', async () => {
  const framedBy = async () => {
    const page = await server.fetch('/pay/box');
    expect([page.status, page.headers.get('Cache-Control')]).toEqual([200, 'no-store']);
    expect(page.headers.get('Content-Type')).toContain('text/html');
    expect(page.headers.get('Permissions-Policy')).toContain(
      'payment=(self "https://js.stripe.com"',
    );
    expect(await page.text()).toContain('id="box"');
    const rules = page.headers.get('Content-Security-Policy') ?? '';
    expect(rules).toContain('https://js.stripe.com');
    expect(rules).toContain('https://challenges.cloudflare.com');
    return /frame-ancestors (.*)$/.exec(rules)?.[1];
  };
  expect(await framedBy()).toBe("'none'");
  const allowed = await owner.post('/api/v1/sites/change', {
    site_id: siteId,
    name: 'Our website',
    origins: [WEBSITE, 'https://example.com'],
    returns: [],
    allows: { sign_in: true, payment: true },
    version: 1,
  });
  expect(allowed).not.toMatchObject({ status: 409 });
  expect(await framedBy()).toBe(`${WEBSITE} https://example.com`);
  // The file itself, and all other pages, are for no website.
  for (const path of ['/pay-box', '/pay/ord_1']) {
    const page = await server.fetch(path);
    expect(page.headers.get('Content-Security-Policy')).toContain("frame-ancestors 'none'");
  }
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

it('counts in a test on a flag what a page of any website says', async () => {
  const ours = (path: string, input?: object) => call(ourOrigin, path, input, { cookie });
  const shares = ['on', 'off'].map((variation) => ({ variation, share_bps: 5000 }));
  const split = { type: 'set_otherwise', serve: { type: 'split', shares } };
  const test = { key: 'help', environment: 'test' };
  const steps = [{ type: 'turn_on' }, split];
  await ours('/api/v1/flags/set', { ...test, steps, version: 1, flag_version: 1 });
  const counting = { type: 'happened', event: 'asked' };
  const measure = { counting, more_is_better: true, hours: 24 };
  await ours('/api/v1/flags/metrics/create', { key: 'asked', name: 'Asked', measure });
  const judging = { method: 'sequential', sure_at_bps: 9500 };
  const plan = {
    name: 'Help',
    present: 'off',
    metrics: ['asked'],
    judging,
    days: 14,
    visitors: 20,
  };
  const made = await ours('/api/v1/flags/tests/create', { ...test, plan });
  const flag_test_id = textAt(await made.json(), 'flag_test_id');
  const started = await ours('/api/v1/flags/tests/start', { flag_test_id, version: 1 });
  expect(started.status).toBe(200);

  const asked = await call(ELSEWHERE, '/api/v1/flags/evaluate?visitor=v&environment=test');
  const given: unknown = await asked.json();
  expect(given).toMatchObject({ flags: { help: { flag_test_id } } });
  // Visitors until someone has each of the two.
  const visitors = new Map<string, string>();
  for (let number = 0; visitors.size < 2 && number < 60; number += 1) {
    const visitor = `v-${String(number)}`;
    const asks = `/api/v1/flags/evaluate?visitor=${visitor}&environment=test&flags=help`;
    const answer: unknown = await (await call(ELSEWHERE, asks)).json();
    visitors.set(textAt(answer, 'flags', 'help', 'variation'), visitor);
  }
  for (const [variation, visitor] of visitors) {
    const saw = { flag_test_id, variation, visitor };
    const seen = await call(ELSEWHERE, '/api/v1/flags/seen', saw);
    expect([seen.status, ...reads(seen)]).toEqual([200, '*', null]);
  }
  const did = { event_id: 'e-1', event: 'asked', visitor: visitors.get('on') };
  const tracked = await call(ELSEWHERE, '/api/v1/flags/track', did);
  expect(tracked.status).toBe(200);
  const results = `/api/v1/flags/tests/results?flag_test_id=${flag_test_id}`;
  const found = await ours(results);
  const readings = [{ variation: 'on' }, { variation: 'off' }];
  expect(await found.json()).toMatchObject({
    found: { seen: [1, 1], metrics: [{ key: 'asked', readings }] },
  });
});

it('turns a flag off for a service that calls its address, and not for one that only looks', async () => {
  const given = async () => {
    const answer = await call(ELSEWHERE, '/api/v1/flags/evaluate?visitor=v&flags=help');
    return answer.json();
  };
  const variation = (key: string) => ({ flags: { help: { variation: key } } });
  expect((await server.fetch(pulledAt)).status).toBe(404);
  expect(await given()).toMatchObject(variation('on'));
  expect((await server.fetch(pulledAt, { method: 'POST' })).ok).toBe(true);
  expect(await given()).toMatchObject(variation('off'));
  const guessed = await server.fetch('/t/guessed', { method: 'POST' });
  expect(guessed.status).toBe(404);
});

it("counts the visitors behind a website's own server, each for themselves", async () => {
  const wanted = { site_id: siteId, name: 'Our server', days: 30 };
  const made = await owner.post('/api/v1/sites/keys/create', wanted);
  const key = { 'Openmind-Site-Key': textAt(made, 'key') };
  const asks = async (visitor: string, more: Record<string, string> = key) => {
    const from = { ...more, 'Openmind-Visitor': visitor };
    // No such code, so each call is a guess.
    const typed = {
      type: 'code',
      challenge_id: 'cha_00000000010000000000000000',
      code: '00000000',
    };
    const { status } = await call(WEBSITE, `${session}/finish`, typed, from);
    return status;
  };
  expect(await asks('192.0.2.7')).toBe(422);
  // 30 fit in a minute. A new minute may begin on the way, so this goes on for two at most.
  let last = 0;
  for (let guess = 0; guess < 61 && last !== 429; guess += 1) {
    last = await asks('192.0.2.7');
  }
  expect(last).toBe(429);
  // The next visitor of the same server is not slowed down by that, and a neighbour is the same.
  expect(await asks('2001:db8::7')).toBe(422);
  expect(await asks('::ffff:192.0.2.7')).toBe(429);
  // Who does not say it in a way we can read is told so.
  for (const odd of ['192.0.2.8:51234', '192.0.2.8, 198.51.100.1', '']) {
    expect(await asks(odd)).toBe(400);
  }
  const elsewhere = await call(ELSEWHERE, '/api/v1/schedule', undefined, key);
  expect(await elsewhere.json()).toMatchObject({ code: 'site_key_over' });
  await owner.post('/api/v1/sites/keys/end', { site_key_id: textAt(made, 'site_key_id') });
  expect(await asks('192.0.2.9')).toBe(403);
  // What anyone may see needs no key.
  const here = await call(WEBSITE, '/api/v1/public/sites/here', undefined, key);
  expect(here.status).toBe(200);
});

it("gives the rules of the flags to a website's own server alone", async () => {
  const wanted = { site_id: siteId, name: 'Decides flags', days: 30 };
  const made = await owner.post('/api/v1/sites/keys/create', wanted);
  const key = { 'Openmind-Site-Key': textAt(made, 'key') };
  const rules = '/api/v1/flags/rules?environment=test';
  // It asks for itself, so it names no visitor.
  const answer: unknown = await (await call(WEBSITE, rules, undefined, key)).json();
  expect(textAt(answer, 'draw_key')).toMatch(/^[\w-]{86}$/);
  expect(answer).toMatchObject({
    flags: { help: { setting: { is_on: true }, tests: [{ rule: null }] } },
  });
  expect((await call(WEBSITE, rules)).status).toBe(403);
  expect((await call(WEBSITE, rules, undefined, { cookie })).status).toBe(403);
  // The script decides the same as the instance, for each visitor.
  const asking = { instance: ourOrigin, site: WEBSITE, key: key['Openmind-Site-Key'] };
  const all = openFlagRules({ ...asking, environment: 'test' });
  const network = '192.0.2.7';
  for (let number = 0; number < 12; number += 1) {
    const visitor = `s-${String(number)}`;
    const given = all.for({ flags: ['help'], visitor, network, wait: 5_000 });
    await given.ready;
    const asks = `/api/v1/flags/evaluate?visitor=${visitor}&environment=test&flags=help`;
    const variation = textAt(
      await (await call(ELSEWHERE, asks)).json(),
      'flags',
      'help',
      'variation',
    );
    expect(given.variation('help')).toBe(variation);
    given.close();
  }
  // What it counts is counted for its visitor.
  const shown = { environment: 'test', shown: { help: { on: 1 } } };
  const count = async (more: Record<string, string>) =>
    (await call(WEBSITE, '/api/v1/flags/shown', shown, { ...key, ...more })).status;
  expect([await count({}), await count({ 'Openmind-Visitor': '192.0.2.7' })]).toEqual([400, 200]);
  await owner.post('/api/v1/sites/keys/end', { site_key_id: textAt(made, 'site_key_id') });
  expect((await call(WEBSITE, rules, undefined, key)).status).toBe(403);
});

it('believes nobody without a good key who the visitor is, and lets no page send one', async () => {
  const typed = { type: 'code', challenge_id: 'cha_00000000010000000000000000', code: '00000000' };
  const guess = (number: number, key: object) =>
    call(WEBSITE, `${session}/finish`, typed, {
      'CF-Connecting-IP': '198.51.100.9',
      'Openmind-Visitor': `192.0.2.${String(number)}`,
      ...key,
    });
  const madeUp = { 'Openmind-Site-Key': 'osk.made-up' };
  const seen = new Set<number>();
  // 30 a minute. A minute can end in between, so that the count begins anew.
  for (let number = 0; number < 70 && !seen.has(429); number += 1) {
    const { status } = await guess(number, madeUp);
    seen.add(status);
  }
  expect([...seen]).toEqual([403, 429]);
  const first = await server.fetch(`${session}/finish`, {
    method: 'OPTIONS',
    headers: {
      Origin: WEBSITE,
      'Access-Control-Request-Method': 'POST',
      'Access-Control-Request-Headers': 'openmind-site-key',
    },
  });
  const allowed = first.headers.get('Access-Control-Allow-Headers') ?? '';
  expect(allowed.toLowerCase()).not.toContain('site-key');
});
