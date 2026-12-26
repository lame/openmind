import { createHash } from 'node:crypto';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const back = 'http://127.0.0.1:4711/back';
const verifier = 'a-verifier-that-only-the-program-knows-0123456789';

/** Walks the whole way that a program and its person take, and gives the program its tokens. */
async function connect(): Promise<{ client_id: string; tokens: unknown }> {
  const refused = await server.fetch('/mcp', { method: 'POST', body: '{}' });
  expect(refused.status).toBe(401);
  const challenge = refused.headers.get('WWW-Authenticate') ?? '';
  const about = /resource_metadata="([^"]+)"/.exec(challenge)?.[1] ?? '';
  const read = async (path: string): Promise<unknown> => (await server.fetch(path)).json();
  const resource = await read(new URL(about).pathname);
  const issuer = textAt(resource, 'authorization_servers', 0);
  expect(issuer).toBe(owner.origin);
  const server_ = await read('/.well-known/oauth-authorization-server');

  const program = { name: 'Helper', redirect_uris: ['http://127.0.0.1/back'] };
  const client_id = textAt(await owner.post('/api/v1/agents/programs/add', program), 'client_id');
  const asked = {
    client_id,
    redirect_uri: back,
    response_type: 'code',
    state: 'a state',
    code_challenge: createHash('sha256').update(verifier).digest('base64url'),
    code_challenge_method: 'S256',
    resource: textAt(resource, 'resource'),
  };
  const query = new URLSearchParams(asked).toString();
  expect(textAt(server_, 'authorization_endpoint')).toBe(`${issuer}/oauth/authorize`);
  const page = await server.fetch(`/oauth/authorize?${query}`);
  expect(await page.text()).toContain('<div id="app">');
  expect(page.headers.get('Content-Security-Policy')).toContain("frame-ancestors 'none'");
  expect(await owner.get(`/api/v1/agents/asked?${query}`)).toMatchObject({
    type: 'ask',
    program: 'Helper',
    returns_to: { type: 'this_computer' },
  });
  const scopes = ['read_public', 'read_studio', 'draft', 'edit_offer', 'edit_schedule'];
  const allowed = await owner.post('/api/v1/agents/allow', { asked, scopes, days: 30 });
  const answer = new URL(textAt(allowed, 'address')).searchParams;
  expect([answer.get('state'), answer.get('iss')]).toEqual(['a state', issuer]);
  const response = await ask(new URL(textAt(server_, 'token_endpoint')).pathname, {
    grant_type: 'authorization_code',
    code: answer.get('code') ?? '',
    client_id,
    redirect_uri: back,
    code_verifier: verifier,
    resource: asked.resource,
  });
  expect([response.status, response.headers.get('Cache-Control')]).toEqual([200, 'no-store']);
  return { client_id, tokens: await response.json() };
}

const ask = (path: string, form: Record<string, string>) =>
  server.fetch(path, {
    method: 'POST',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
    body: new URLSearchParams(form).toString(),
  });

const mcp = (token: string, name: string, input: object) =>
  server.fetch('/mcp', {
    method: 'POST',
    headers: {
      Authorization: `Bearer ${token}`,
      'MCP-Protocol-Version': '2026-07-28',
      'Mcp-Method': 'tools/call',
      'Mcp-Name': name,
    },
    body: JSON.stringify({
      jsonrpc: '2.0',
      id: 1,
      method: 'tools/call',
      params: {
        name,
        arguments: input,
        _meta: {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientCapabilities': {},
        },
      },
    }),
  });

it("lets an assistant plan a studio's week, which happens once a person agrees", async () => {
  const { client_id, tokens } = await connect();
  const token = textAt(tokens, 'access_token');
  const call = async (name: string, input: object): Promise<unknown> => {
    const answer: unknown = await (await mcp(token, name, input)).json();
    return JSON.parse(textAt(answer, 'result', 'content', 0, 'text'));
  };

  const studio_id = textAt(await call('list_places', {}), 'items', 0, 'studio', 'studio_id');
  const inDays = (days: number) =>
    new Date(performance.timeOrigin + performance.now() + days * 24 * 60 * 60 * 1000)
      .toISOString()
      .slice(0, 10);
  const day = inDays(7);
  const plan = { minutes: 60, capacity: 12, online_capacity: 0 };
  const repeats = { every_weeks: 1, until: null };
  const service_id = { made_by: 1, field: 'service_id' };
  const series = (days: string[], time: string) => ({
    action: 'create_series',
    input: {
      studio_id,
      service_id,
      from: day,
      repeats: { ...repeats, days },
      plan: { ...plan, time },
    },
  });
  const proposal = await call('propose_changes', {
    idempotency_key: 'week-1',
    title: 'The first week',
    changes: [
      {
        action: 'create_service',
        input: {
          kind: 'class',
          copy: { en: { name: 'Slow Flow', summary: '', description: '' } },
          minutes: 60,
          default_capacity: 12,
          delivery: 'in_person',
        },
      },
      series(['monday', 'wednesday', 'friday'], '09:30'),
      series(['tuesday', 'thursday'], '18:00'),
    ],
  });
  const set = {
    change_set_id: textAt(proposal, 'change_set_id'),
    preview_hash: textAt(proposal, 'preview_hash'),
  };
  // It reaches clients, so the assistant cannot do it alone.
  const alone = await call('apply_changes', { ...set, idempotency_key: 'apply-1' });
  expect(textAt(alone, 'code')).toBe('needs_person');

  const open = await owner.get('/api/v1/change-sets');
  expect(open).toMatchObject({ items: [{ title: 'The first week', program: 'Helper' }] });
  await owner.post('/api/v1/change-sets/apply', set);

  const week = await call('get_office_schedule', { studio_id, from: day, to: inDays(13) });
  expect(JSON.stringify(week).match(/"session_id"/g)?.length).toBe(5);

  // An hour later it asks for its next token, until the owner stops it.
  const next = () =>
    ask('/oauth/token', {
      grant_type: 'refresh_token',
      refresh_token: textAt(tokens, 'refresh_token'),
      client_id,
    });
  expect((await next()).status).toBe(200);
  await owner.post('/api/v1/agents/grants/stop-all', { everyone: true });
  expect(await (await next()).json()).toEqual({ error: 'invalid_grant' });
  const stopped = await mcp(token, 'list_places', {});
  expect(stopped.status).toBe(401);
  expect(stopped.headers.get('WWW-Authenticate')).toContain('error="invalid_token"');
});

it('does not take the sign-in of a person for that of a program', async () => {
  const response = await server.fetch('/mcp', {
    method: 'POST',
    headers: { Authorization: 'Bearer not-a-token' },
    body: '{}',
  });
  expect(response.status).toBe(401);
});
