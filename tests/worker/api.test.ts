import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('crates/api/wrangler.jsonc');
beforeAll(() => server.listen());
afterAll(() => server.close());

it('is healthy once the database has the shape this release expects', async () => {
  const response = await server.fetch('/api/health');
  expect([response.status, await response.text()]).toEqual([200, 'ok']);
});
