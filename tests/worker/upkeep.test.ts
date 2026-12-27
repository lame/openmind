import { createTestHarness } from 'wrangler';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { built } from './server.ts';
import { openStudio, textAt } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const KEY = 'K'.repeat(43);
const WRONG = 'W'.repeat(43);
const RELEASE = '2026.12.26';

const withKey = createTestHarness({
  workers: [{ config: built(CONFIG, { UPKEEP_KEY: KEY, RELEASE }) }],
});
const withoutKey = createTestHarness({ workers: [{ config: built(CONFIG) }] });
const shortKey = createTestHarness({
  workers: [{ config: built(CONFIG, { UPKEEP_KEY: 'too-short' }) }],
});

beforeAll(() => Promise.all([withKey.listen(), withoutKey.listen(), shortKey.listen()]));
afterAll(() => Promise.all([withKey.close(), withoutKey.close(), shortKey.close()]));

const key = { Authorization: `Bearer ${KEY}` };

const reference: unknown = expect.stringMatching(/^ref_[0-9a-z]{26}$/);
const problem = (code: string, status: number) => ({ code, status, reference });

const valueAt = (answer: unknown, ...path: readonly (string | number)[]): unknown =>
  path.reduce<unknown>(
    (part, step) => (part instanceof Object ? Reflect.get(part, step) : undefined),
    answer,
  );

it('shuts the door without a key at the Worker, a long enough key, or a right one', async () => {
  const refusals = await Promise.all([
    // One that is not there at all reads the same.
    withKey.fetch('/api/upkeep/nothing', { headers: key }),
    withoutKey.fetch('/api/upkeep/state', { headers: key }),
    shortKey.fetch('/api/upkeep/state', { headers: key }),
    withKey.fetch('/api/upkeep/state', { headers: { Authorization: `Bearer ${WRONG}` } }),
    withKey.fetch('/api/upkeep/state'),
    withKey.fetch('/api/upkeep/backup', { headers: key }),
    withKey.fetch('/api/upkeep/state', { method: 'POST', headers: key }),
  ]);
  const bodies = await Promise.all(
    refusals.map(async (response) => {
      expect(response.status).toBe(404);
      expect(response.headers.get('Cache-Control')).toBe('no-store');
      return response.text();
    }),
  );
  for (const body of bodies) {
    const answer: unknown = JSON.parse(body);
    expect(answer).toMatchObject(problem('not_found', 404));
  }
});

it('is ready before the set-up, and asks for a backup after it', async () => {
  const readState = async () => {
    const response = await withKey.fetch('/api/upkeep/state', { headers: key });
    expect(response.status).toBe(200);
    expect(response.headers.get('Cache-Control')).toBe('no-store');
    const answer: unknown = await response.json();
    return answer;
  };
  const before = await readState();
  expect(textAt(before, 'database')).toBe('ready');
  expect(textAt(before, 'release')).toBe(RELEASE);
  expect(valueAt(before, 'is_set_up')).toBe(false);
  expect(valueAt(before, 'has_root_key')).toBe(true);

  const early = await withKey.fetch('/api/upkeep/backup', { method: 'POST', headers: key });
  expect(early.status).toBe(503);
  expect(await early.json()).toEqual(problem('not_set_up', 503));

  await openStudio(withKey);
  const asked = await withKey.fetch('/api/upkeep/backup', { method: 'POST', headers: key });
  expect(asked.status).toBe(202);
  expect(asked.headers.get('Cache-Control')).toBe('no-store');
  const asked_at = textAt(await asked.json(), 'asked_at');
  const newestGood = async () => {
    const state = await readState();
    const at = valueAt(state, 'backup', 'newest_good_at');
    return typeof at === 'string' ? at : null;
  };
  await expect
    .poll(
      async () => {
        const at = await newestGood();
        return at !== null && Date.parse(at) >= Date.parse(asked_at);
      },
      { timeout: 20_000 },
    )
    .toBe(true);
  expect(valueAt(await readState(), 'is_set_up')).toBe(true);
}, 60_000);
