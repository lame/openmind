import { createHash, createHmac } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
const WEBSITE = 'https://www.example.com';
const BACK = `${WEBSITE}/auth/back`;
const VERIFIER = 'a-verifier-that-only-the-server-of-the-website-knows';
let owner: Awaited<ReturnType<typeof openStudio>>;
let siteId = '';
let key = '';

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  owner = await openStudio(server);
  const site = await owner.post('/api/v1/sites/create', {
    name: 'Our website',
    origins: [WEBSITE],
    returns: [BACK],
    allows: { sign_in: true, payment: false },
  });
  siteId = textAt(site, 'site_id');
  const made = await owner.post('/api/v1/sites/keys/create', {
    site_id: siteId,
    name: 'Our server',
    days: 30,
  });
  key = textAt(made, 'key');
});
afterAll(() => server.close());

/** What the server of the website sends, with its key as a user name and password. */
const say = (path: string, form: Record<string, string>, secret = key) =>
  server.fetch(path, {
    method: 'POST',
    headers: {
      Authorization: `Basic ${Buffer.from(`${siteId}:${secret}`).toString('base64')}`,
      'Content-Type': 'application/x-www-form-urlencoded',
    },
    body: new URLSearchParams(form).toString(),
  });

const claimsIn = (token: string): unknown => {
  const [head = '', body = '', mark = ''] = token.split('.');
  const own = createHmac('sha256', key).update(`${head}.${body}`).digest('base64url');
  expect(mark).toBe(own);
  return JSON.parse(Buffer.from(body, 'base64url').toString());
};

it('says where everything is, in the form of the standard', async () => {
  const found = await server.fetch('/oidc/.well-known/openid-configuration');
  expect(found.status).toBe(200);
  const issuer = `${owner.origin}/oidc`;
  expect(await found.json()).toMatchObject({
    issuer,
    authorization_endpoint: `${issuer}/authorize`,
    token_endpoint: `${issuer}/token`,
    userinfo_endpoint: `${issuer}/userinfo`,
    end_session_endpoint: `${issuer}/sign-out`,
    code_challenge_methods_supported: ['S256'],
    id_token_signing_alg_values_supported: ['HS256'],
  });
  const keys = await server.fetch('/oidc/keys');
  expect(await keys.json()).toEqual({ keys: [] });
});

it('signs someone in on a website that has its own server', async () => {
  const asked = {
    client_id: siteId,
    redirect_uri: BACK,
    response_type: 'code',
    scope: 'openid email offline_access',
    state: 'a-state',
    nonce: 'a-nonce',
    code_challenge: createHash('sha256').update(VERIFIER).digest('base64url'),
    code_challenge_method: 'S256',
  };
  const question = await owner.get(
    `/api/v1/sites/openid/asked?${new URLSearchParams(asked).toString()}`,
  );
  expect(question).toMatchObject({ type: 'ask', host: 'www.example.com' });
  const allowed = await owner.post('/api/v1/sites/openid/allow', { asked });
  const address = new URL(textAt(allowed, 'address'));
  expect(`${address.origin}${address.pathname}`).toBe(BACK);
  expect(address.searchParams.get('state')).toBe('a-state');
  const form = {
    grant_type: 'authorization_code',
    code: address.searchParams.get('code') ?? '',
    redirect_uri: BACK,
    code_verifier: VERIFIER,
  };

  const wrongKey = await say('/oidc/token', form, 'osk.wrong');
  expect(wrongKey.status).toBe(401);
  expect(wrongKey.headers.get('WWW-Authenticate')).toContain('Basic');
  const given = await say('/oidc/token', form);
  expect(given.status).toBe(200);
  expect(given.headers.get('Cache-Control')).toContain('no-store');
  const tokens: unknown = await given.json();
  expect(claimsIn(textAt(tokens, 'id_token'))).toMatchObject({
    iss: `${owner.origin}/oidc`,
    aud: siteId,
    nonce: 'a-nonce',
    email: 'ana@example.com',
  });

  const info = await server.fetch('/oidc/userinfo', {
    headers: { Authorization: `Bearer ${textAt(tokens, 'access_token')}` },
  });
  expect([info.status, await info.json()]).toMatchObject([200, { email: 'ana@example.com' }]);

  const renewed = await say('/oidc/token', {
    grant_type: 'refresh_token',
    refresh_token: textAt(tokens, 'refresh_token'),
  });
  expect(renewed.status).toBe(200);
  const newer: unknown = await renewed.json();
  const ended = await say('/oidc/revoke', { token: textAt(newer, 'refresh_token') });
  expect(ended.status).toBe(200);
  const after = await server.fetch('/oidc/userinfo', {
    headers: { Authorization: `Bearer ${textAt(newer, 'access_token')}` },
  });
  expect(after.status).toBe(401);
  expect(after.headers.get('WWW-Authenticate')).toBe('Bearer error="invalid_token"');
});

it('answers nothing without a token, nor what it does not know', async () => {
  const nobody = await server.fetch('/oidc/userinfo');
  expect([nobody.status, nobody.headers.get('WWW-Authenticate')]).toEqual([401, 'Bearer']);
  expect((await server.fetch('/oidc/token')).status).toBe(404);
  const odd = await say('/oidc/token', { grant_type: 'password' });
  expect([odd.status, await odd.json()]).toMatchObject([400, { error: 'unsupported_grant_type' }]);
});
