import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { at, classFor, type Owner, openStudio, textAt } from './studio.ts';

const tryOut = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
const real = serve('crates/api/wrangler.jsonc');
const empty = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
const MAIL = '/api/try-out/mail?to=ben@example.com';
const PAGE = 'http://localhost:3000';
let owner: Owner;
let realOwner: Owner;
beforeAll(async () => {
  owner = await openStudio(tryOut);
  realOwner = await openStudio(real);
  await realOwner.post('/api/v1/company/go-live', {});
  await empty.listen();
});
afterAll(() => Promise.all([tryOut.close(), real.close(), empty.close()]));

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

it('takes over what anyone can read at a real studio, under the same ids', async () => {
  const { studio_id, session_id } = await classFor(realOwner, 7);
  await realOwner.post('/api/v1/studios/open', { studio_id });
  await realOwner.post('/api/v1/products/create', {
    terms: { type: 'pack', uses: 10, valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Ten visits' } },
    on_sale: true,
    coverage: [{}],
    price: 15_000,
  });
  const read = async (of: typeof real, path: string): Promise<unknown> =>
    (await of.fetch(path)).json();
  const day = (later: number) =>
    new Date(performance.timeOrigin + later * 86_400_000).toISOString().slice(0, 10);
  const schedule = `/api/v1/schedule?studio_id=${studio_id}&from=${day(0)}&to=${day(7)}`;
  const facts = await read(real, '/api/v1/public/studio');
  const items = at(await read(real, schedule), ['items']);
  const fill = (of: typeof real) =>
    of.fetch('/api/try-out/fill', {
      method: 'POST',
      body: JSON.stringify({ facts, schedules: [{ studio_id, items }] }),
    });
  expect((await fill(empty)).status).toBe(200);
  expect(await read(empty, schedule)).toMatchObject({ items: [{ session_id, places_left: 7 }] });
  const copied = await read(empty, '/api/v1/public/studio');
  expect(copied).toMatchObject({
    company: { name: 'Harbour Yoga', features: ['try_out'] },
    products: { items: [{ price: 15_000 }] },
  });
  for (const part of ['studios', 'services', 'products']) {
    expect(at(copied, [part])).toEqual(at(facts, [part]));
  }

  expect((await fill(empty)).status).toBe(409);
  expect((await fill(real)).status).toBe(404);
});
