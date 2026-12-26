import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { classFor, type Owner, openStudio, numberAt, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

it('gives the last seat to one of fifty who want it at once', async () => {
  await owner.post('/api/v1/company/go-live', {});
  const where = await classFor(owner, 1);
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

/** A private hour with the owner, who can be booked all day, and the moment it could begin. */
async function privateHour(): Promise<Record<string, string>> {
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  await owner.post('/api/v1/studios/open', { studio_id });
  const person_id = textAt(await owner.get('/api/v1/me'), 'person_id');
  const service = await owner.post('/api/v1/services/create', {
    kind: 'appointment',
    copy: { en: { name: 'Private hour', summary: '', description: '' } },
    minutes: 60,
    default_capacity: 1,
    delivery: 'in_person',
  });
  const product = await owner.post('/api/v1/products/create', {
    terms: { type: 'drop_in', valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Private hour', summary: '' } },
    coverage: [{}],
    price: 9000,
    on_sale: true,
  });
  const option = await owner.post('/api/v1/appointments/options/create', {
    option: {
      service_id: textAt(service, 'service_id'),
      product_id: textAt(product, 'product_id'),
      copy: { en: { name: '60 minutes', summary: '' } },
      minutes: 60,
      people_max: 1,
      held_at: 'studio',
      way: 'at_once',
      paid: 'after',
      uses: 1,
      staff: [{ person_id }],
    },
  });
  const days = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];
  const whose = new URLSearchParams({ studio_id, person_id });
  const hours = await owner.get(`/api/v1/appointments/hours?${whose.toString()}`);
  await owner.post('/api/v1/appointments/hours/set', {
    studio_id,
    person_id,
    version: numberAt(hours, 'hours_version'),
    hours: days.map((weekday) => ({
      on: { type: 'every', weekday },
      from: '09:00',
      until: '17:00',
      open: true,
    })),
  });
  const appointment_option_id = textAt(option, 'appointment_option_id');
  const day = new Date(performance.timeOrigin + 3 * 86_400_000).toISOString().slice(0, 10);
  const query = new URLSearchParams({ studio_id, appointment_option_id, from: day, to: day });
  const times = await owner.get(`/api/v1/appointments/times?${query.toString()}`);
  const starts_at = textAt(times, 'items', 0, 'when', 'starts_at');
  return { studio_id, appointment_option_id, starts_at };
}

it('gives a private time to one of two who take it at once', async () => {
  const time = await privateHour();
  const people = ['Eve', 'Flo'].map(async (given_name) => {
    const details = { given_name, family_name: 'Test' };
    return textAt(await owner.post('/api/v1/people/create', { details }), 'person_id');
  });
  const instructor_id = textAt(await owner.get('/api/v1/me'), 'person_id');
  const wishes = (await Promise.all(people)).map((person_id) =>
    owner.post('/api/v1/appointments/book-for-client', { ...time, instructor_id, person_id }),
  );
  const outcomes = await Promise.allSettled(wishes);
  const refused = outcomes.filter((outcome) => outcome.status === 'rejected');
  expect(refused).toHaveLength(1);
  expect(String(refused[0]?.reason)).toContain('instructor_taken');
  await expect(owner.post('/api/v1/appointments/book', time)).rejects.toThrow('time_taken');
});
