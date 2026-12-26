import { execFile } from 'node:child_process';
import { createServer, request } from 'node:http';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let origin = '';
let key = '';
/** The official tests cannot sign in, so this puts the key on each of their requests. */
const withKey = createServer((asked, answer) => {
  const { method, headers, url } = asked;
  const { host, hostname, port } = new URL(origin);
  // The key is good only at the address it was made for.
  const own = { ...headers, host, authorization: `Bearer ${key}` };
  const options = { hostname, port, path: url, method, headers: own };
  const passed = request(options, (response) => {
    answer.writeHead(response.statusCode ?? 500, response.headers);
    response.pipe(answer);
  });
  asked.pipe(passed);
});
beforeAll(async () => {
  const owner = await openStudio(server);
  origin = owner.origin;
  const wanted = { name: 'Tests', scopes: ['read_public'], days: 1 };
  key = textAt(await owner.post('/api/v1/agents/keys/create', wanted), 'key');
  await new Promise<void>((ready) => withKey.listen(0, '127.0.0.1', ready));
});
afterAll(async () => {
  withKey.close();
  await server.close();
});

/** Runs one scenario of the official tests, and gives the names of the checks that failed. */
function failures(scenario: string, version: string): Promise<string[]> {
  const bound = withKey.address();
  const port = typeof bound === 'object' && bound ? bound.port : 0;
  const url = `http://127.0.0.1:${String(port)}/mcp`;
  return run(['server', '--url', url, '--scenario', scenario, '--spec-version', version]);
}

function run(asked: readonly string[]): Promise<string[]> {
  return new Promise((resolve, reject) => {
    execFile('npx', ['--no-install', 'conformance', ...asked], (_, printed) => {
      if (/Passed: \d+\/\d+/.test(printed)) {
        resolve([...printed.matchAll(/\[(\S+) *\] \S*FAILURE/g)].map(([, name]) => name ?? ''));
      } else {
        reject(new Error(printed));
      }
    });
  });
}

it.concurrent.each([
  ['tools-list', '2026-07-28', []],
  ['http-header-validation', '2026-07-28', []],
  ['server-initialize', '2025-11-25', []],
  ['ping', '2025-11-25', []],
  ['tools-list', '2025-11-25', []],
  // The checks that fail ask for tools made only for these tests, or for lists we do not have.
  [
    'server-stateless',
    '2026-07-28',
    [
      'sep-2575-server-rejects-undeclared-capability',
      'sep-2575-missing-capability-http-400',
      'sep-2575-http-server-no-independent-requests-on-stream',
      'sep-2575-server-no-log-without-loglevel',
    ],
  ],
  [
    'caching',
    '2026-07-28',
    [
      'sep-2549-prompts-list-caching-hints',
      'sep-2549-resources-list-caching-hints',
      'sep-2549-resources-templates-list-caching-hints',
    ],
  ],
])('passes the official MCP tests: %s, version %s', async (scenario, version, expected) => {
  expect(await failures(scenario, version)).toEqual(expected);
});

it('passes the official tests of a server that gives out tokens', async () => {
  const scenario = 'authorization-server-metadata-endpoint';
  expect(await run(['authorization', '--url', origin, '--scenario', scenario])).toEqual([]);
});

it('refuses a page of another site', async () => {
  const headers = { Origin: 'https://elsewhere.example', Authorization: `Bearer ${key}` };
  const response = await server.fetch('/mcp', { method: 'POST', headers, body: '{}' });
  expect(response.status).toBe(403);
});
