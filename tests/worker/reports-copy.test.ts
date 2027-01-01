import { afterAll, expect, it } from 'vitest';
import { reportsCopy } from './reports-copy.ts';
import { serve } from './server.ts';
import { openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
afterAll(() => server.close());

const { tell, isFull, number } = reportsCopy(server);

/** Without the time up to which it counts. */
const untimed = (report: unknown) => JSON.stringify(report).replace(/"counted_until":"[^"]*"/, '');

it('keeps a copy for reports by itself, and answers without it while there is none', async () => {
  const owner = await openStudio(server);
  await expect.poll(isFull, { timeout: 20_000 }).toBe(true);

  const now = () => performance.timeOrigin + performance.now();
  const day = new Date(now()).toISOString().slice(0, 10);
  const report = async () => {
    const path = `/api/v1/reports/attendance?from=${day.slice(0, 8)}01&until=${day}`;
    const answer = await owner.get(path);
    const at = Date.parse(textAt(answer, 'counted_until'));
    expect(now() - at).toBeLessThan(20_000);
    return untimed(answer);
  };

  // Whoever opens a report has what changed just before.
  const before = await number();
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
  const fromCopy = await report();
  expect(await number()).toBeGreaterThan(before);

  // As if it was put back in time: it stands at a place that the company does not know.
  await tell({ Begin: [{ number: 1, mark: 'of another time' }, '2027-01-01T00:00:00Z'] });
  expect(await isFull()).toBe(false);
  expect(await report()).toEqual(fromCopy);
});
