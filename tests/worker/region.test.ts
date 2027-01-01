import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { serve } from './server.ts';

describe.each([
  { near: ' ENAM ', status: 200 },
  { near: 'US East', status: 503 },
  { near: '', status: 503 },
])('the region "$near"', ({ near, status }) => {
  const server = serve('crates/api/wrangler.jsonc', { NEAR: near });
  beforeAll(() => server.listen());
  afterAll(() => server.close());

  it(`answers ${String(status)}, so that no database is made in a wrong place`, async () => {
    expect((await server.fetch('/api/health')).status).toBe(status);
  });
});
