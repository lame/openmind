import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

/** A class tomorrow for this many people, and the studio it is in. */
async function classFor(capacity: number): Promise<{ studio_id: string; session_id: string }> {
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const service = await owner.post('/api/v1/services/create', {
    kind: 'class',
    copy: { en: { name: 'Morning flow', summary: '', description: '' } },
    minutes: 60,
    default_capacity: capacity,
    delivery: 'in_person',
  });
  const plan = { time: '09:30', minutes: 60, capacity, online_capacity: 0 };
  const made = await owner.post('/api/v1/sessions/create', {
    studio_id,
    service_id: textAt(service, 'service_id'),
    day: new Date(performance.timeOrigin + 3 * 86_400_000).toISOString().slice(0, 10),
    plan: { ...plan, room_id: null, instructor_id: null },
  });
  return { studio_id, session_id: textAt(made, 'session_id') };
}

it('gives the last seat to one of fifty who want it at once', async () => {
  await owner.post('/api/v1/company/go-live', {});
  const where = await classFor(1);
  const people = Array.from({ length: 50 }, async (_, number) => {
    const details = { given_name: `Client ${number}`, family_name: 'Test' };
    return textAt(await owner.post('/api/v1/people/create', { details }), 'person_id');
  });
  const wishes = (await Promise.all(people)).map((person_id) =>
    owner.post('/api/v1/desk/book', { ...where, person_id }),
  );
  const outcomes = await Promise.allSettled(wishes);
  const refused = outcomes.filter((outcome) => outcome.status === 'rejected');
  expect(outcomes.length - refused.length).toBe(1);
  for (const { reason } of refused) {
    expect(String(reason)).toContain('session_full');
  }
  const query = new URLSearchParams(where).toString();
  const roster = await owner.get(`/api/v1/desk/roster?${query}`);
  expect(roster).toMatchObject({ items: [{ state: 'booked', payment: 'open' }] });
});
