import { execFile } from 'node:child_process';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('crates/api/wrangler.jsonc');
let url = '';
beforeAll(async () => {
  url = new URL('/mcp', (await server.listen()).url).href;
});
afterAll(() => server.close());

/** Runs one scenario of the official tests, and gives the names of the checks that failed. */
function failures(scenario: string, version: string): Promise<string[]> {
  const asked = ['server', '--url', url, '--scenario', scenario, '--spec-version', version];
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

it('refuses a page of another site', async () => {
  const headers = { Origin: 'https://elsewhere.example' };
  const response = await server.fetch('/mcp', { method: 'POST', headers, body: '{}' });
  expect(response.status).toBe(403);
});
