import { afterAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { classFor, mailSince, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
afterAll(() => server.close());

// News is gathered for a minute before it is told.
it('tells a client that they are booked, with a file for their calendar', {
  timeout: 120_000,
}, async () => {
  const owner = await openStudio(server);
  await owner.post('/api/v1/company/go-live', {});
  const where = await classFor(owner, 5);
  const details = { given_name: 'Zoë', family_name: 'Test' };
  const person = await owner.post('/api/v1/people/create', { details });
  const person_id = textAt(person, 'person_id');
  await owner.post('/api/v1/people/contacts/add', {
    person_id,
    address: { type: 'email', email: 'zoe@example.com' },
  });
  const since = performance.timeOrigin + performance.now();
  await owner.post('/api/v1/desk/book', { ...where, person_id });
  const wait = { timeout: 90_000, interval: 500 };
  await expect.poll(() => mailSince(since, '.txt'), wait).toContain('Hi Zoë,\n\nYou are booked:');
  const file = mailSince(since, '.ics');
  expect(file).toMatch(/^BEGIN:VCALENDAR\r\n/);
  expect(file).toContain('SUMMARY:Morning flow\r\n');
});
