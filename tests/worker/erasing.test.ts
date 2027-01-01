import { createHash } from 'node:crypto';
import { setTimeout } from 'node:timers/promises';
import { createTestHarness } from 'wrangler';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { reportsCopy } from './reports-copy.ts';
import { built } from './server.ts';
import { at, openStudio, textAt } from './studio.ts';

const KEY = 'E'.repeat(43);
const hash = createHash('sha256').update(KEY).digest('base64url');

interface Env extends Record<string, unknown> {
  readonly FILES: {
    put(name: string, value: string): Promise<unknown>;
    get(name: string): Promise<{ text(): Promise<string> } | null>;
  };
}

const server = createTestHarness({
  workers: [{ config: built('crates/api/wrangler.jsonc', {}) }],
});
const copy = reportsCopy(server);
const files = async () => (await server.getWorker<Env>().getEnv()).FILES;

beforeAll(async () => {
  await server.listen();
  await (await files()).put(`upkeep/door/${hash}`, 'open');
});
afterAll(() => server.close());

async function ask(method: string, path: string): Promise<unknown> {
  const headers = { Authorization: `Bearer ${KEY}` };
  const response = await server.fetch(`/api/upkeep/${path}`, {
    method,
    headers,
  });
  expect(response.ok).toBe(true);
  return response.json();
}

async function backUp(): Promise<string> {
  const asked = Date.parse(textAt(await ask('POST', 'backup'), 'asked_at'));
  const newest = async () => {
    const made = at(await ask('GET', 'state'), ['backup', 'newest_good_at']);
    return typeof made === 'string' ? Date.parse(made) : 0;
  };
  await expect.poll(newest, { timeout: 20_000 }).toBeGreaterThanOrEqual(asked);
  return textAt(await ask('GET', 'state'), 'backup', 'newest_good_id');
}

it('joins two records, erases that client, notes it in the bucket, and erases them again after a restore', async () => {
  const owner = await openStudio(server);
  const add = async (email: string) => {
    const details = {
      given_name: 'Eve',
      family_name: 'Marsh',
      pronouns: '',
      born_on: null,
      language: null,
    };
    const made = await owner.post('/api/v1/people/create', { details, email, phone: null });
    return textAt(made, 'person_id');
  };
  const person_id = await add('eve@example.com');
  const other_id = await add('eve.marsh@example.com');
  const pair = `keep_id=${person_id}&other_id=${other_id}`;
  const obstacles = at(await owner.get(`/api/v1/people/compare?${pair}`), ['obstacles']);
  expect(obstacles).toEqual([]);
  await owner.post('/api/v1/people/join', { keep_id: person_id, other_id });
  const old = await backUp();
  expect(
    at(await owner.get(`/api/v1/people/erasure?person_id=${person_id}`), ['unsettled']),
  ).toEqual([]);
  await expect.poll(copy.isFull, { timeout: 20_000 }).toBe(true);
  await owner.post('/api/v1/people/erase', {
    person_id,
    typed_name: 'Eve Marsh',
  });

  const isKept = async () => at(await owner.get('/api/v1/erasures'), ['items', 0, 'is_kept']);
  await expect.poll(isKept, { timeout: 20_000 }).toBe(true);
  // The copy for reports loses them by itself, and only then are they said to be gone.
  const openAt = async () => at(await owner.get('/api/v1/erasures'), ['items', 0, 'open_at']);
  await expect.poll(openAt, { timeout: 20_000 }).toEqual([]);
  const note = await (await files()).get(`erasures/${person_id}`);
  const text = (await note?.text()) ?? '';
  expect(text).not.toBe('');
  expect(text).not.toMatch(/marks|Erased|eve/);

  await backUp();
  const before = await copy.number();
  const done = { outcome: 'restored', knows_today: true };
  expect(await ask('POST', `restore?backup=${old}`)).toMatchObject(done);
  // The object ends a moment after its answer.
  await setTimeout(1_000);
  const beside = at(await ask('GET', `restore?backup=${old}`), ['tables']);
  // Only the owner's own address is left, and the copy had all three.
  expect(beside).toContainEqual({
    table: 'contact_points',
    rows_then: 3,
    rows_now: 1,
  });
  expect(beside).toContainEqual({ table: 'people', rows_then: 3, rows_now: 3 });

  // Most timed work stands still now. But what is there has another list of changes, so the copy for
  // reports is filled anew at once.
  const isNew = async () => (await copy.isFull()) && (await copy.number()) !== before;
  await expect.poll(isNew, { timeout: 20_000 }).toBe(true);
}, 90_000);
