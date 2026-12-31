import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('crates/api/wrangler.jsonc');
beforeAll(() => server.listen());
afterAll(() => server.close());

it('does not show a picture for an address that is not ours, and other sites may see so', async () => {
  const forged = '/api/v1/public/emails/picture/med_00000000010000000000000000.madeup';
  const response = await server.fetch(forged);
  expect(response.status).toBe(404);
  expect(response.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
});
