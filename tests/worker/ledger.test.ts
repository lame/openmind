import { createHash } from 'node:crypto';
import { setTimeout } from 'node:timers/promises';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type FakeStorage, openStorage } from './storage-stand-in.ts';
import { at, openStudio, type Owner, textAt } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const SOON = { timeout: 15_000 };
const DAY_MS = 86_400_000;
const KEY = 'K'.repeat(43);

interface Env extends Record<string, unknown> {
  readonly FILES: { put(name: string, value: string): Promise<unknown> };
  readonly TRIAL_RESTORE: {
    getByName(name: string): {
      fetch(
        address: string,
        asked: { method: string; body: string },
      ): Promise<{ json(): Promise<unknown> }>;
    };
  };
}

describe('with a ledger at another company', () => {
  let storage: FakeStorage;
  let server: ReturnType<typeof serve>;
  let owner: Owner;
  const changes = () => [...storage.kept.keys()].filter((name) => name.includes('/changes/'));
  /** Once nothing more comes, everything from before is there. */
  const settled = async () => {
    let before = -1;
    const isSame = () => {
      const now = changes().length;
      const same = now > 0 && now === before;
      before = now;
      return same;
    };
    await expect.poll(isSame, { timeout: 15_000, interval: 1_000 }).toBe(true);
    return before;
  };
  const ask = async (path: string, method = 'POST'): Promise<unknown> => {
    const headers = { Authorization: `Bearer ${KEY}` };
    const response = await server.fetch(`/api/upkeep/${path}`, { method, headers });
    const answer: unknown = await response.json();
    expect([response.status, answer]).toEqual([200, answer]);
    return answer;
  };
  beforeAll(async () => {
    storage = await openStorage();
    server = serve(CONFIG, storage.vars);
    await server.listen();
    const door = createHash('sha256').update(KEY).digest('base64url');
    const env = await server.getWorker<Env>().getEnv();
    await env.FILES.put(`upkeep/door/${door}`, 'open');
    expect(at(await ask('state', 'GET'), ['is_set_up'])).toBe(false);
    await setTimeout(500);
    // Nobody is in it yet, and an empty copy would be the newest one there.
    expect(storage.asked).toEqual([]);
    owner = await openStudio(server);
  });
  afterAll(async () => {
    await server.close();
    storage.close();
  });

  it('sends a change as soon as it is saved, sealed and locked', async () => {
    const before = await settled();
    await owner.post('/api/v1/tags/create', { name: 'Hidden regulars', color: '#336699' });
    await expect.poll(() => changes().length, SOON).toBeGreaterThan(before);

    const names = changes().sort();
    const [folder] = (names[0] ?? '').split('/changes/');
    expect(names).toEqual(
      names.map((_, place) => `${String(folder)}/changes/${String(place).padStart(12, '0')}`),
    );
    for (const { bytes, mode, until } of storage.kept.values()) {
      expect(mode).toBe('COMPLIANCE');
      const days = (Date.parse(until) - performance.timeOrigin - performance.now()) / DAY_MS;
      expect(days).toBeGreaterThan(89.9);
      expect(days).toBeLessThan(90.1);
      expect(bytes.toString('latin1')).not.toContain('Hidden regulars');
    }
  });

  it('brings a full copy there by itself', async () => {
    const full = () => [...storage.kept.keys()].filter((name) => name.includes('/full/'));
    await expect
      .poll(full, { timeout: 110_000 })
      .toContainEqual(expect.stringMatching(/manifest$/));
  }, 120_000);

  it('puts a state together from there, and the proof reads the same files', async () => {
    await owner.post('/api/v1/tags/create', { name: 'After the copy', color: '#336699' });
    await settled();
    const rebuilt = await ask('ledger/rebuild');
    expect(rebuilt).toMatchObject({ outcome: 'rebuilt', erased_since: 0, has_doubles: false });
    const id = textAt(rebuilt, 'backup_id');
    const state = await ask('state', 'GET');
    expect(at(state, ['backup', 'newest_good_id'])).not.toBe(id);
    const preview = await ask(`restore?backup=${id}`, 'GET');
    expect(at(preview, ['tables'])).toContainEqual({ table: 'tags', rows_then: 2, rows_now: 2 });

    const then = encodeURIComponent('2001-01-01T00:00:00Z');
    const never = { outcome: 'refused', why: 'no_copy' };
    expect(await ask(`ledger/rebuild?at=${then}`)).toMatchObject(never);

    const [folder = ''] = [...storage.kept.keys()].filter((name) => name.endsWith('/manifest'));
    const [generation = '', , copy = ''] = folder.split('/');
    const env = await server.getWorker<Env>().getEnv();
    const pair = { generation, older: copy, newer: copy };
    const proof = await env.TRIAL_RESTORE.getByName('trial').fetch('https://trial.internal/prove', {
      method: 'POST',
      body: JSON.stringify(pair),
    });
    expect(await proof.json()).toMatchObject({ came: 'same' });
  }, 60_000);

  it('goes on without the other company, and sends what waited once it is back', async () => {
    const before = await settled();
    storage.fails(true);
    const asked = storage.asked.length;
    await owner.post('/api/v1/tags/create', { name: 'While it is away', color: '#336699' });
    await expect.poll(() => storage.asked.length, SOON).toBeGreaterThan(asked + 1);
    expect(changes()).toHaveLength(before);
    // Nobody presses anything now: it wakes by itself.
    storage.fails(false);
    await expect.poll(() => changes().length, { timeout: 40_000 }).toBeGreaterThan(before);
    const health = await owner.get('/api/v1/upkeep/health');
    expect(at(health, ['troubles'])).toEqual([]);
    expect(at(health, ['ledger_at'])).toBeTypeOf('string');
  }, 60_000);

  it('restores what came from there, and then begins anew by itself', async () => {
    const id = textAt(await ask('ledger/rebuild'), 'backup_id');
    const before = new Set([...storage.kept.keys()].map((name) => name.split('/')[0]));
    await owner.post('/api/v1/tags/create', { name: 'Too late', color: '#336699' });
    const done = await ask(`restore?backup=${id}&without_backup=yes`);
    expect(done).toMatchObject({ outcome: 'restored', knows_today: true });
    await setTimeout(1_000);
    const preview = await ask(`restore?backup=${id}`, 'GET');
    expect(at(preview, ['tables'])).toContainEqual({ table: 'tags', rows_then: 3, rows_now: 3 });
    const news = () =>
      [...storage.kept.keys()].filter((name) => !before.has(name.split('/')[0])).length;
    await expect.poll(news, SOON).toBeGreaterThan(0);
  }, 60_000);

  it('tries each rule of the bucket, and leaves nothing that counts', async () => {
    const tried = await ask('ledger/try');
    const all = [
      'takes_files',
      'each_name_once',
      'only_locked',
      'no_longer_lock',
      'marked_stays',
      'nothing_removed',
      'marked_goes_later',
    ];
    expect(tried).toEqual({ rules: all.map((rule) => ({ rule, holds: 'yes' })) });
    expect([...storage.kept.keys()].filter((name) => name.startsWith('tries/'))).toEqual([]);
  });

  it('fills a new installation with the same root secret', async () => {
    const other = serve(CONFIG, storage.vars);
    try {
      await other.listen();
      const env = await other.getWorker<Env>().getEnv();
      const door = createHash('sha256').update(KEY).digest('base64url');
      await env.FILES.put(`upkeep/door/${door}`, 'open');
      const headers = { Authorization: `Bearer ${KEY}` };
      const there = async (path: string, method = 'POST'): Promise<unknown> =>
        (await other.fetch(`/api/upkeep/${path}`, { method, headers })).json();
      expect(at(await there('state', 'GET'), ['is_set_up'])).toBe(false);
      const id = textAt(await there('ledger/rebuild'), 'backup_id');
      const generations = new Set([...storage.kept.keys()].map((name) => name.split('/')[0]));
      const done = await there(`restore?backup=${id}&without_backup=yes`);
      expect(done).toMatchObject({ outcome: 'restored' });
      expect(at(await there('state', 'GET'), ['is_set_up'])).toBe(true);
      // From here on it sends by itself.
      const news = () =>
        [...storage.kept.keys()].filter((name) => !generations.has(name.split('/')[0])).length;
      await expect.poll(news, SOON).toBeGreaterThan(0);
    } finally {
      await other.close();
    }
  }, 60_000);

  it('begins anew when a person asks for it', async () => {
    const generations = () => new Set([...storage.kept.keys()].map((name) => name.split('/')[0]));
    const before = generations().size;
    expect(await ask('ledger/anew')).toEqual({ has_begun: true });
    await expect.poll(() => generations().size, SOON).toBeGreaterThan(before);
  });
});

it('sends nothing with settings that are not whole, and runs as before', async () => {
  const storage = await openStorage();
  const server = serve(CONFIG, { ...storage.vars, LEDGER_BUCKET: 'Not a name' });
  try {
    await server.listen();
    const owner = await openStudio(server);
    await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
    expect(storage.asked).toEqual([]);
    const health = await owner.get('/api/v1/upkeep/health');
    expect(at(health, ['troubles'])).toEqual(['ledger_off']);
  } finally {
    await server.close();
    storage.close();
  }
});
