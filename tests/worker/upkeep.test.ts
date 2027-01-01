import { createHash } from 'node:crypto';
import { setTimeout } from 'node:timers/promises';
import { createTestHarness, type TestHarness } from 'wrangler';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { built } from './server.ts';
import { at, openStudio, textAt } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const KEY = 'K'.repeat(43);
const WRONG = 'W'.repeat(43);
const RELEASE = '2026.12.26';

interface Env extends Record<string, unknown> {
  readonly FILES: {
    put(name: string, value: string): Promise<unknown>;
    delete(name: string): Promise<void>;
  };
}

const server = () =>
  createTestHarness({ workers: [{ config: built(CONFIG, { RELEASE, UPKEEP_KEY: KEY }) }] });
const open = server();
const shut = server();
const restored = server();

const hashOf = (key: string) => createHash('sha256').update(key).digest('base64url');
const doorOf = (key: string) => `upkeep/door/${hashOf(key)}`;

/** As the installer does it from outside. */
async function leaveKey(at: TestHarness, key: string): Promise<void> {
  const env = await at.getWorker<Env>().getEnv();
  await env.FILES.put(doorOf(key), 'open');
}

beforeAll(async () => {
  await Promise.all([open.listen(), shut.listen(), restored.listen()]);
  await Promise.all([leaveKey(open, KEY), leaveKey(restored, KEY)]);
});
afterAll(() => Promise.all([open.close(), shut.close(), restored.close()]));

const key = { Authorization: `Bearer ${KEY}` };

const reference: unknown = expect.stringMatching(/^ref_[0-9a-z]{26}$/);
const problem = (code: string, status: number) => ({ code, status, reference });

async function ask(of: TestHarness, method: string, path: string, wanted = 200): Promise<unknown> {
  const response = await of.fetch(`/api/upkeep/${path}`, { method, headers: key });
  const answer: unknown = await response.json();
  expect([response.status, answer]).toEqual([wanted, answer]);
  expect(response.headers.get('Cache-Control')).toBe('no-store');
  return answer;
}

it('stays shut without a key in the bucket, or with a wrong one', async () => {
  const wrong = { headers: { Authorization: `Bearer ${WRONG}` } };
  const refusals = await Promise.all([
    // One that is not there at all reads the same.
    open.fetch('/api/upkeep/nothing', { headers: key }),
    // A variable of the Worker with this key opens nothing.
    shut.fetch('/api/upkeep/state', { headers: key }),
    open.fetch('/api/upkeep/state', wrong),
    open.fetch('/api/upkeep/state', { headers: { Authorization: `Bearer ${hashOf(KEY)}` } }),
    open.fetch('/api/upkeep/state'),
    open.fetch('/api/upkeep/backup', { headers: key }),
    open.fetch('/api/upkeep/restore', { method: 'POST' }),
    open.fetch('/api/upkeep/state', { method: 'POST', headers: key }),
  ]);
  for (const response of refusals) {
    expect(response.status).toBe(404);
    expect(response.headers.get('Cache-Control')).toBe('no-store');
    expect(await response.json()).toMatchObject(problem('not_found', 404));
  }
});

it('is ready before the set-up, asks for a backup after it, and ends with the key', async () => {
  const before = await ask(open, 'GET', 'state');
  const wanted = { database: 'ready', release: RELEASE, is_set_up: false, has_root_key: true };
  expect(before).toMatchObject({ ...wanted, held: null });
  expect(await ask(open, 'POST', 'backup', 503)).toEqual(problem('not_set_up', 503));
  expect(await ask(open, 'GET', 'backups')).toEqual({ items: [] });

  await openStudio(open);
  await backUp(open);
  expect(at(await ask(open, 'GET', 'state'), ['is_set_up'])).toBe(true);

  const env = await open.getWorker<Env>().getEnv();
  await env.FILES.delete(doorOf(KEY));
  await ask(open, 'GET', 'state', 404);
}, 60_000);

/** Asks for one, and waits until it is there. */
async function backUp(of: TestHarness): Promise<string> {
  const asked = Date.parse(textAt(await ask(of, 'POST', 'backup', 202), 'asked_at'));
  const newest = async () => {
    const made = at(await ask(of, 'GET', 'state'), ['backup', 'newest_good_at']);
    return typeof made === 'string' ? Date.parse(made) : 0;
  };
  // Not too often, or the door refuses for a minute.
  await expect.poll(newest, { interval: 500, timeout: 20_000 }).toBeGreaterThanOrEqual(asked);
  return textAt(await ask(of, 'GET', 'state'), 'backup', 'newest_good_id');
}

/** The object ends a moment after its answer. What reaches it just then gets an error. */
const itsNextObject = () => setTimeout(1_000);

it('puts an old backup in the place of the data, and holds what may have gone out', async () => {
  const owner = await openStudio(restored);
  const old = await backUp(restored);
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });

  const preview = await ask(restored, 'GET', `restore?backup=${old}`);
  expect(preview).toMatchObject({ backup: { backup_id: old, can: 'restore' } });
  expect(at(preview, ['tables'])).toContainEqual({ table: 'tags', rows_then: 0, rows_now: 1 });
  const missing = 'restore?backup=bak_00000000070000000000000000';
  const refused = { outcome: 'refused', why: 'not_there' };
  expect(await ask(restored, 'POST', missing)).toEqual(refused);

  const fresh = await backUp(restored);
  const done = { outcome: 'restored', memberships_held: 0, knows_today: true };
  expect(await ask(restored, 'POST', `restore?backup=${old}`)).toEqual(done);

  await itsNextObject();
  expect(at(await ask(restored, 'GET', 'state'), ['held'])).toMatchObject({ messages: [] });
  await expect(owner.get('/api/v1/tags')).rejects.toThrow('needs_sign_in');
  const after = await ask(restored, 'GET', `restore?backup=${fresh}`);
  expect(at(after, ['tables'])).toContainEqual({ table: 'tags', rows_then: 1, rows_now: 0 });

  await ask(restored, 'POST', 'held?then=perhaps', 404);
  await ask(restored, 'POST', 'held?then=drop');
  expect(at(await ask(restored, 'GET', 'state'), ['held'])).toBe(null);

  // What was there before the restore comes back in the same way.
  const again = await ask(restored, 'POST', `restore?backup=${fresh}&without_backup=yes`);
  expect(again).toEqual(done);
  await itsNextObject();
  const back = await ask(restored, 'GET', `restore?backup=${old}`);
  expect(at(back, ['tables'])).toContainEqual({ table: 'tags', rows_then: 0, rows_now: 1 });
}, 90_000);
