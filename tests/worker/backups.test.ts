import { afterAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
afterAll(() => server.close());

const LIST = '/api/v1/upkeep/backups';

it('backs up by itself, and restores it in an empty database', async () => {
  const owner = await openStudio(server);
  const newest = async () => {
    const list = await owner.get(LIST);
    return `${textAt(list, 'items', 0, 'state')} ${textAt(list, 'items', 0, 'trial')}`;
  };
  await expect.poll(newest, { timeout: 20_000 }).toBe('checked equal');

  const first = textAt(await owner.get(LIST), 'items', 0, 'backup_id');
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
  const compared = await owner.get(`${LIST}/compare?backup_id=${first}`);
  const text = JSON.stringify(compared);
  expect(text).toContain('{"table":"people","rows_then":1,"rows_now":1}');
  expect(text).toContain('{"table":"tags","rows_then":0,"rows_now":1}');

  await owner.post(`${LIST}/make`, {});
  const count = async () => {
    const list = await owner.get(LIST);
    return list instanceof Object && 'items' in list && Array.isArray(list.items)
      ? list.items.length
      : 0;
  };
  await expect.poll(count, { timeout: 20_000 }).toBe(2);
});
