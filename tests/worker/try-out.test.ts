import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const tryOut = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
const real = serve('crates/api/wrangler.jsonc');
const MAIL = '/api/try-out/mail?to=ben@example.com';
const PAGE = 'http://localhost:3000';
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(tryOut);
  await openStudio(real);
});
afterAll(() => Promise.all([tryOut.close(), real.close()]));

const post = async (path: string, input: object): Promise<unknown> => {
  const headers = {
    Origin: PAGE,
    'Idempotency-Key': `press-of-${path.replaceAll('/', '-')}`,
  };
  const response = await tryOut.fetch(path, {
    method: 'POST',
    headers,
    body: JSON.stringify(input),
  });
  expect(response.headers.get('Access-Control-Allow-Origin')).toBe(PAGE);
  return response.json();
};

it('signs someone in on a page of this computer, with the code from its own mail', async () => {
  const session = '/api/v1/sites/session';
  const challenge_id = textAt(
    await post(`${session}/start`, { email: 'ben@example.com' }),
    'challenge_id',
  );
  let code = '';
  const read = async () => {
    const mail = await (await tryOut.fetch(MAIL)).text();
    code = /\b\d{4} \d{4}\b/.exec(mail)?.[0] ?? '';
    return code;
  };
  await expect.poll(read, { timeout: 20_000 }).not.toBe('');
  const visitor = await post(`${session}/finish`, {
    type: 'code',
    challenge_id,
    code,
  });
  expect(visitor).toMatchObject({ type: 'signed_in', renews: false });
});

it('says that it is a try-out, and a real one does not', async () => {
  const facts = async (of: typeof real) => (await of.fetch('/api/instance')).json();
  expect(await facts(tryOut)).toMatchObject({ features: ['try_out'] });
  expect(await facts(real)).toMatchObject({ features: [] });
});

it('is never found in a real one: no mail to read, and no page of this computer', async () => {
  expect((await real.fetch(MAIL)).status).toBe(404);
  const here = '/api/v1/public/sites/here';
  const asks = async (of: typeof real) =>
    (await of.fetch(here, { headers: { Origin: PAGE } })).json();
  expect(await asks(real)).toMatchObject({ listed: false });
  expect(await asks(tryOut)).toMatchObject({ listed: true });
  expect(owner.origin).toMatch(/^http:/);
});
