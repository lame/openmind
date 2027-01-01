import { createHash } from 'node:crypto';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { hasLocalAmazon, openLocalAmazon } from './local-amazon.ts';
import { serve } from './server.ts';
import { at, openStudio, type Owner, textAt } from './studio.ts';

const KEY = 'K'.repeat(43);

interface Env extends Record<string, unknown> {
  readonly FILES: { put(name: string, value: string): Promise<unknown> };
}

type Server = ReturnType<typeof serve>;

async function open(vars: Readonly<Record<string, string>>): Promise<Server> {
  const server = serve('crates/api/wrangler.jsonc', vars);
  await server.listen();
  const door = createHash('sha256').update(KEY).digest('base64url');
  const env = await server.getWorker<Env>().getEnv();
  await env.FILES.put(`upkeep/door/${door}`, 'open');
  return server;
}

async function ask(server: Server, path: string, method = 'POST'): Promise<unknown> {
  const headers = { Authorization: `Bearer ${KEY}` };
  const response = await server.fetch(`/api/upkeep/${path}`, { method, headers });
  const answer: unknown = await response.json();
  expect([response.status, answer]).toEqual([200, answer]);
  return answer;
}

// Our own stand-in does what we think that Amazon does. This one was written by others, and takes
// the very template that a person uploads.
describe.skipIf(!hasLocalAmazon() && process.env['CI'] === undefined)(
  'with a local copy of Amazon',
  () => {
    let amazon: Awaited<ReturnType<typeof openLocalAmazon>>;
    let server: Server;
    let owner: Owner;
    beforeAll(async () => {
      amazon = await openLocalAmazon();
      server = await open(amazon.vars);
      owner = await openStudio(server);
    }, 120_000);
    afterAll(async () => {
      await server.close();
      amazon.close();
    });

    it('makes the bucket from our template, and its rules hold', async () => {
      expect(at(await ask(server, 'ledger/try'), ['rules'])).toEqual([
        { rule: 'takes_files', holds: 'yes' },
        { rule: 'each_name_once', holds: 'yes' },
        { rule: 'only_locked', holds: 'yes' },
        // The copy does not know `s3:object-lock-remaining-retention-days`. Only Amazon can show it.
        { rule: 'no_longer_lock', holds: 'no' },
        { rule: 'marked_stays', holds: 'yes' },
        { rule: 'nothing_removed', holds: 'yes' },
        { rule: 'marked_goes_later', holds: 'yes' },
      ]);
    });

    it('brings everything there, and a new installation gets it back', async () => {
      await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
      const copied = async () => at(await ask(server, 'state', 'GET'), ['ledger', 'copied_at']);
      await expect.poll(copied, { timeout: 110_000, interval: 1_000 }).toBeTypeOf('string');
      await owner.post('/api/v1/tags/create', { name: 'After the copy', color: '#336699' });
      const health = await owner.get('/api/v1/upkeep/health');
      expect(at(health, ['troubles'])).toEqual([]);

      const other = await open(amazon.vars);
      try {
        const tags = async () => {
          const id = textAt(await ask(other, 'ledger/rebuild'), 'backup_id');
          const preview = await ask(other, `restore?backup=${id}`, 'GET');
          return { id, tables: at(preview, ['tables']) };
        };
        const all = { table: 'tags', rows_then: 2, rows_now: 0 };
        await expect
          .poll(async () => (await tags()).tables, { timeout: 20_000, interval: 2_000 })
          .toContainEqual(all);
        const { id } = await tags();
        const done = await ask(other, `restore?backup=${id}&without_backup=yes`);
        expect(done).toMatchObject({ outcome: 'restored' });
        expect(at(await ask(other, 'state', 'GET'), ['is_set_up'])).toBe(true);
      } finally {
        await other.close();
      }
    }, 180_000);
  },
);
