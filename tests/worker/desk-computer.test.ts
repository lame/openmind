import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { openStudio, type Owner, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const DESK = '/api/v1/auth/desk';
const PIN = '204918';
let presses = 0;
const post = (path: string, body: object, cookie: string, origin = owner.origin) => {
  presses += 1;
  const key = `press-at-desk-${String(presses).padStart(5, '0')}`;
  return server.fetch(path, {
    method: 'POST',
    headers: { cookie, Origin: origin, 'Idempotency-Key': key },
    body: JSON.stringify(body),
  });
};
const read = async (path: string, cookie: string) =>
  (await server.fetch(path, { headers: { cookie } })).json();
const pairs = (set: readonly string[]) => set.map((one) => one.split(';')[0] ?? '');

it('keeps a browser ready: two cookies, a PIN, and nothing for other pages or after its end', async () => {
  await owner.post(`${DESK}/pin/set`, { pin: PIN });
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const where = { studio_id, name: 'Front desk', lock_minutes: 15 };
  const made = await post(`${DESK}/computers/register`, where, owner.cookie());
  expect(made.status).toBe(200);
  const desk_computer_id = textAt(await made.json(), 'desk_computer_id');
  const set = made.headers.getSetCookie();
  expect(pairs(set).map((one) => one.split('=')[0])).toEqual([
    '__Host-openmind',
    '__Host-openmind-desk',
  ]);
  for (const one of set) {
    expect(one).toContain('Path=/; Secure; HttpOnly; SameSite=Lax');
  }
  const [turn = '', computer = ''] = pairs(set);

  expect((await post('/api/v1/auth/sign-out', {}, `${turn}; ${computer}`)).status).toBe(200);
  expect(await read('/api/instance', computer)).toMatchObject({ desk_computer: true });
  expect(await read('/api/instance', turn)).toMatchObject({ desk_computer: false });
  const shown = await read(DESK, computer);
  expect(shown).toMatchObject({ computer: { name: 'Front desk', people: [{ name: 'Ana' }] } });
  const person_id = textAt(shown, 'computer', 'people', 0, 'person_id');
  const name = { person_id, pin: PIN };

  const elsewhere = await post(`${DESK}/unlock`, name, computer, 'https://evil.example');
  expect(elsewhere.status).not.toBe(200);
  expect(elsewhere.headers.getSetCookie()).toEqual([]);
  expect((await post(`${DESK}/unlock`, name, '')).status).toBe(404);
  const came = await post(`${DESK}/unlock`, name, computer);
  expect(came.status).toBe(200);
  const [next = ''] = pairs(came.headers.getSetCookie());
  const both = `${next}; ${computer}`;
  expect(await read('/api/v1/me', both)).toMatchObject({ desk: { full: false } });
  expect(await read('/api/v1/auth/sessions', both)).toMatchObject({ code: 'needs_strong_sign_in' });

  const which = { studio_id, desk_computer_id };
  const early = await post(`${DESK}/computers/end`, which, both);
  expect(await early.json()).toMatchObject({ code: 'needs_strong_sign_in' });
  const step = await (await post('/api/v1/auth/second-step/start', {}, both)).json();
  const proof = { type: 'authenticator', code: owner.nextCode() };
  const challenge_id = textAt(step, 'challenge_id');
  const shownAgain = { challenge_id, client: 'web', proof };
  expect((await post('/api/v1/auth/second-step/finish', shownAgain, both)).status).toBe(200);
  expect(await read('/api/v1/me', both)).toMatchObject({ desk: { full: true } });
  expect((await post(`${DESK}/computers/end`, which, both)).status).toBe(200);
  expect(await read('/api/v1/me', both)).toMatchObject({ code: 'needs_sign_in' });
  expect(await read(DESK, computer)).toEqual({ computer: null });
});
