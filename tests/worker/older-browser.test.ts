import { createHmac, hkdfSync } from 'node:crypto';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { ROOT_SECRET, serve } from './server.ts';
import { at, type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const PHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X)';
const INSTANCE = '/api/instance';

interface Asked {
  readonly method?: string;
  readonly headers?: Record<string, string>;
  readonly exchange?: string;
  readonly body?: string;
}

/** Asks over a connection that Cloudflare says used this exchange of keys. */
function ask(
  path: string,
  { method = 'GET', headers = {}, exchange = 'X25519', body }: Asked = {},
) {
  const init = {
    method,
    headers: { 'User-Agent': PHONE, ...headers },
    redirect: 'manual' as const,
    ...(body !== undefined && { body }),
    cf: { tlsClientKeyExchangeGroup: exchange },
  };
  return server.fetch(path, init);
}

async function codeOf(answer: ReturnType<typeof ask>): Promise<string> {
  const response = await answer;
  expect(response.status).toBe(403);
  return textAt(await response.json(), 'code');
}

it('tells a browser what connection it has, and lets a client go on', async () => {
  for (const [exchange, connection] of [
    ['X25519', 'older'],
    ['NONE', 'older'],
    ['X25519MLKEM768', 'post_quantum'],
    ['UNK', 'unknown'],
  ] as const) {
    const answer = await ask(INSTANCE, { exchange });
    expect(textAt(await answer.json(), 'connection'), exchange).toBe(connection);
  }
  const service = await ask(INSTANCE, { headers: { 'User-Agent': 'made-up-service/1.0' } });
  expect(textAt(await service.json(), 'connection')).toBe('unknown');
});

it('refuses staff everywhere but where they leave', async () => {
  const headers = { cookie: owner.cookie(), Origin: owner.origin };
  for (const path of [INSTANCE, '/api/v1/me', '/api/v1/people', '/mcp', '/api/v1/live-updates']) {
    expect(await codeOf(ask(path, { headers })), path).toBe('old_connection');
  }
  expect((await ask('/api/v1/me', { headers, exchange: 'X25519MLKEM768' })).status).toBe(200);
  // An app sends no cookie, and has a name of its own.
  const app = {
    'User-Agent': 'made-up-app/1.0',
    Authorization: `Bearer ${owner.cookie().split('=')[1]}`,
  };
  expect(await codeOf(ask('/api/v1/me', { headers: app }))).toBe('old_connection');
  expect((await ask('/api/v1/me', { headers: app, exchange: 'X25519MLKEM768' })).status).toBe(200);
  const json = {
    ...headers,
    'Content-Type': 'application/json',
    'Idempotency-Key': 'a-made-up-key-for-counting',
  };
  const noted = await ask('/api/v1/browsers/note', { method: 'POST', headers: json, body: '{}' });
  expect(noted.status).toBe(200);
  const seen = await owner.get('/api/v1/browsers?days=1');
  expect(at(seen, ['items', 0])).toMatchObject({ of: 'staff', older: 1, post_quantum: 0 });
});

it('refuses clients too once the studio says so', async () => {
  await owner.post('/api/v1/browsers/set', { clients: 'refuse' });
  for (const path of [INSTANCE, '/api/v1/schedule']) {
    expect(await codeOf(ask(path)), path).toBe('old_connection');
  }
  const website = { Origin: 'https://www.example.com' };
  const refused = await ask('/api/v1/schedule', { headers: website });
  expect(refused.headers.get('Access-Control-Allow-Origin')).toBe('https://www.example.com');
  expect(textAt(await refused.json(), 'code')).toBe('old_connection');
  const accept = { Accept: 'text/html,application/xhtml+xml,*/*;q=0.8' };
  const opened = await ask('/api/v1/auth/outside/return', { headers: accept });
  expect([opened.status, opened.headers.get('Location')]).toEqual([302, '/']);
  expect((await ask('/', { headers: accept })).status).toBe(200);
});

it('lets in what services call and what emails lead to', async () => {
  for (const [method, path] of [
    ['OPTIONS', '/api/v1/schedule'],
    ['POST', '/hooks/stripe'],
    ['GET', '/l/made-up'],
    ['POST', '/t/made-up'],
    ['POST', '/u/made-up'],
    ['GET', '/api/v1/public/emails/picture/made-up'],
    ['POST', '/api/v1/marketing-emails/stop'],
    ['POST', '/api/v1/marketing-emails/pause'],
  ] as const) {
    const answer = await ask(path, { method });
    expect(await answer.text(), path).not.toContain('old_connection');
  }
});

/** What the instance that a studio moved away from writes, as `core::moving` makes it. */
function passedMark(path: string): string {
  const root = Buffer.from(ROOT_SECRET, 'base64url');
  const key = Buffer.from(hkdfSync('sha256', root, 'openmind', 'passed on', 64));
  const now = String(Math.floor(performance.timeOrigin + performance.now()));
  const hidden = `openmind-passed-1\n192.0.2.9\n1\nGET\n${path}\n${now}`;
  const mac = createHmac('sha256', key).update(hidden).digest('base64url');
  return `openmind-passed-1.${Buffer.from('192.0.2.9').toString('base64url')}.1.${now}.${mac}`;
}

it('lets in what an instance or the server of a website passes on, by a good mark only', async () => {
  const from = (headers: Record<string, string>) => ask(INSTANCE, { headers });
  expect((await from({ 'Openmind-Passed-On': passedMark(INSTANCE) })).status).toBe(200);
  expect(await codeOf(from({ 'Openmind-Passed-On': passedMark('/api/v1/me') }))).toBe(
    'old_connection',
  );
  const byServer = await from({ 'Openmind-Site-Key': 'made-up' });
  expect(await byServer.text()).not.toContain('old_connection');
});
