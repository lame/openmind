import { afterAll, expect, it, vi } from 'vitest';
import { createTestHarness } from 'wrangler';
import { built, ROOT_SECRET, SETUP_CODE } from './server.ts';
import { openStudio, type Reachable, textAt } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const NAME = 'openmind-api-test';
const TESTS = 'https://pr-12-openmind-api.studio.workers.dev';
/** What the platform makes of the part `previews`, which its local copy does not run. */
function forTests(key: string) {
  const live = built(CONFIG);
  const { previews } = live;
  const vars = { ...previews?.vars, ROOT_SECRET, SETUP_CODE, TEST_KEY: key };
  return { ...live, ...previews, name: NAME, vars };
}

/** It cannot start with the right key, because the live one has to make that first. */
const both = (key: string) => ({
  workers: [{ config: built(CONFIG) }, { config: forTests(key) }],
});
const server = createTestHarness(both('no-key-yet'));
afterAll(() => server.close());

const valuesOf = (answer: unknown) => JSON.stringify(answer);

it('a test deployment gets the values for tests and its own, never one that is live', {
  timeout: 120_000,
}, async () => {
  const live = await openStudio(server);
  const save = (name: string, place: object, value: string) =>
    live.post('/api/v1/variables/save', { name, place, value });
  const twelve = { of: 'deployment', name: 'pr-12' };
  await save('EMAIL_FROM', { of: 'live' }, 'live@example.com');
  await save('RESEND_KEY', { of: 'live' }, 're_live');
  const canSend = async () => valuesOf(await live.get('/api/v1/marketing/campaigns'));
  expect(await canSend()).toContain('"can_send":false');
  await save('MARKETING_FROM', { of: 'live' }, 'live@example.com');
  // It counts at once, without a new deployment.
  expect(await canSend()).toContain('"can_send":true');
  await save('EMAIL_FROM', { of: 'test' }, 'test@example.com');
  await save('MARKETING_FROM', { of: 'test' }, 'news@example.com');
  await save('EMAIL_FROM', twelve, 'twelve@example.com');
  const key = textAt(await live.post('/api/v1/variables/test-key/make', {}), 'key');
  await server.update(both(key));

  const preview: Reachable = {
    listen: () => Promise.resolve({ url: new URL(TESTS) }),
    fetch: (path, asked) => server.getWorker(NAME).fetch(`${TESTS}${path}`, asked),
  };
  // On a busy computer the runtime closes connections while it still changes over. The live one has
  // to be up first, because the other asks it for its values.
  const isUp = { timeout: 20_000, interval: 200 };
  await vi.waitFor(() => live.get('/api/v1/variables'), isUp);
  await vi.waitFor(() => preview.fetch('/'), isUp);
  const tester = await openStudio(preview);
  const got = valuesOf(await tester.get('/api/v1/variables'));
  expect(got).toContain('"is_test":true');
  expect(got).toContain('twelve@example.com');
  expect(got).toContain('news@example.com');
  expect(got).not.toContain('live@example.com');
  expect(got).toMatch(/"name":"RESEND_KEY","is_secret":true,"given":null/);
  // The screen asks for several things at once, also right after it slept. None may go without.
  await server.getWorker(NAME).evictDurableObject('COMPANY_STORE', { name: 'company' });
  const asked = Array.from({ length: 5 }, () => tester.get('/api/v1/variables'));
  for (const answer of await Promise.all(asked)) {
    expect(valuesOf(answer)).toContain('twelve@example.com');
  }
  const refused = tester.post('/api/v1/variables/test-key/make', {});
  await expect(refused).rejects.toThrow('wrong_moment');

  // The live one now knows it by the name in its address.
  const seen = valuesOf(await live.get('/api/v1/variables'));
  expect(seen).toMatch(/"name":"pr-12","seen_at":"20/);
  expect(seen).not.toContain('re_live');
});
