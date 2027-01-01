import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type FakeStorage, openStorage } from './storage-stand-in.ts';
import { at, openStudio, type Owner } from './studio.ts';

const CONFIG = 'crates/api/wrangler.jsonc';
const SOON = { timeout: 15_000 };
const DAY_MS = 86_400_000;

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
  beforeAll(async () => {
    storage = await openStorage();
    server = serve(CONFIG, storage.vars);
    await server.listen();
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
