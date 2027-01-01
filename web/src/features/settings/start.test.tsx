// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

type Step = Schemas['FirstStep'];
const step = (part: Step['part'], more: Partial<Step> = {}): Step => ({
  part,
  standing: 'open',
  waits_for: null,
  ...more,
});
const studio = (studio_id: string, name: string) => ({
  studio: { studio_id, name, locations: [], rooms: [] },
  rooms: [],
  state: 'draft',
  version: 1,
});
const owner: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'company.edit', studio_id: null }],
};
const answers = (items: readonly Step[]) => ({
  '/api/v1/me': owner,
  '/api/v1/first-steps': { items },
  '/api/v1/places': { items: [studio('stu_1', 'Harbour')] },
  '/api/v1/locations/create': {},
  '/api/v1/first-steps/leave-out': { items },
});
const STEPS = [
  step('services', { standing: 'done' }),
  step('address'),
  step('rooms', { waits_for: 'address' }),
  step('team'),
  step('look', { standing: 'left_out' }),
  step('opening'),
];

it('opens the first part that is left, and saves it by itself', async () => {
  const sent = open('/settings/start', answers(STEPS));
  expect(await screen.findByRole('heading', { name: 'Address' })).toBeTruthy();
  expect(screen.getByText('1 of 5 parts are done.')).toBeTruthy();
  await press('Add an address');
  await type('Name', 'Main');
  await type('Street and number', '1 Bay St');
  await type('City', 'Bayside');
  await press('Save');
  await screen.findByText('1 of 5 parts are done.');
  expect(sent).toMatchObject([
    { path: '/api/v1/locations/create', input: { studio_id: 'stu_1', name: 'Main' } },
  ]);
});

it('goes on with the next part that can be filled in', async () => {
  open('/settings/start', answers(STEPS));
  // Rooms wait for an address.
  await press('Next: Team');
  expect(await screen.findByRole('heading', { name: 'Team' })).toBeTruthy();
  const link = screen.getByRole('link', { name: 'Open: Team' });
  expect(link.getAttribute('href')).toBe('/settings/team');
});

it('says what comes before a part', async () => {
  open('/settings/start?part=rooms', answers(STEPS));
  expect(await screen.findByText('First comes: Address')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Add a room' })).toBeNull();
});

it('leaves a part out, and takes it up again, but never the last one', async () => {
  const sent = open('/settings/start?part=team', answers(STEPS));
  await press('We do not need this');
  cleanup();
  const again = open('/settings/start?part=look', answers(STEPS));
  await press('We need this after all');
  const path = '/api/v1/first-steps/leave-out';
  expect(sent).toMatchObject([{ path, input: { part: 'team', left_out: true } }]);
  expect(again).toMatchObject([{ path, input: { part: 'look', left_out: false } }]);
  cleanup();
  open('/settings/start?part=opening', {
    ...answers(STEPS),
    '/api/v1/company': {
      merchants: [{ merchant_id: 'mer_1', name: 'Harbour LLC', state: 'setup' }],
    },
  });
  expect(await screen.findByRole('button', { name: 'Start to take bookings' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'We do not need this' })).toBeNull();
});

it('leads there from the day, as long as no client can book, and lists what was begun', async () => {
  const kept = { step: 2, version: 1, kept_at: '2027-01-04T15:30:00Z', answers: {} };
  open('/today', {
    ...answers(STEPS),
    '/api/v1/company': {
      merchants: [{ merchant_id: 'mer_1', name: 'Harbour LLC', state: 'setup' }],
    },
    '/api/v1/started': {
      items: [
        { ...kept, procedure: 'course', about: 'stu_1' },
        { ...kept, procedure: 'flag_test', about: 'new-heading' },
      ],
    },
  });
  const link = await screen.findByRole('link', { name: 'Go on with the set-up' });
  expect(link.getAttribute('href')).toBe('/settings/start');
  expect(await screen.findByText(/1 of 5 parts are done/)).toBeTruthy();
  const places = ['A course', 'A test'].map((name) =>
    screen.getByRole('link', { name }).getAttribute('href'),
  );
  expect(places).toEqual([
    '/courses?studio=stu_1#go-on-course-stu_1',
    '/marketing/flags/new-heading#go-on-flag_test-new-heading',
  ]);
  expect(screen.getAllByRole('button', { name: /^Throw away: / })).toHaveLength(2);
});
