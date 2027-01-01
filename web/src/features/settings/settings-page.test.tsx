// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { manager, office } from '../../testing/harbour-week.ts';
import { ana, harbour, open, press, pressLast, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

it('lists the parts that someone may change, in their groups', async () => {
  const me = { ...ana, permissions: [{ permission: 'offer.edit', studio_id: 'stu_1' }] };
  open('/settings', { ...office, '/api/v1/me': me });
  const group = await screen.findByRole('region', { name: 'Classes and prices' });
  expect(within(group).getByText('Passes, memberships, taxes and discount codes')).toBeTruthy();
  expect(screen.queryByRole('region', { name: 'Technical' })).toBeNull();
  fireEvent.click(screen.getByRole('link', { name: 'Studios and rooms' }));
  expect(await screen.findByRole('heading', { name: 'Bay' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Close the studio' })).toBeNull();
});

it('says the name of a part once', async () => {
  open('/settings/offer', office);
  await screen.findByRole('heading', { level: 1, name: 'What you offer' });
  expect(screen.queryByRole('heading', { level: 2, name: 'What you offer' })).toBeNull();
});

it('changes the company, and shows its colour', async () => {
  const company = {
    name: 'Harbour Yoga',
    default_language: 'en',
    brand: { color: '#884422' },
    version: 7,
  };
  const sent = open('/settings/company', {
    ...office,
    '/api/instance': { ...harbour, brand: { color: '#884422' } },
    '/api/v1/company': { ...company, merchants: [] },
    '/api/v1/company/change': {},
  });
  await type('Name', 'Harbour');
  const button = screen.getByRole('button', { name: 'Save' });
  expect(button.closest('div[style]')?.getAttribute('style')).toContain('#884422');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ ...company, name: 'Harbour' });
  });
});

it('does not choose a colour that nobody chose', async () => {
  const company = { name: 'Harbour', default_language: 'en', brand: {}, version: 7 };
  const sent = open('/settings/company', {
    ...office,
    '/api/v1/company': { ...company, merchants: [] },
    '/api/v1/company/change': {},
  });
  await type('Name', 'Harbour Yoga');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ name: 'Harbour Yoga', brand: { color: null } });
  });
});

it('sets up a sign-in service with its key', async () => {
  const apple = { provider: 'apple', name: 'Apple', return_address: 'https://x.example/back' };
  const sent = open('/settings/sign-in', {
    ...office,
    '/api/v1/me': {
      ...manager,
      permissions: [{ permission: 'company.edit' }, { permission: 'connections.edit' }],
    },
    '/api/v1/sign-in-providers': { items: [apple] },
    '/api/v1/sign-in-providers/set': {},
  });
  await press('Turn it on');
  expect(await screen.findByText('https://x.example/back')).toBeTruthy();
  for (const [label, text] of [
    [/^Client/, 'com.example'],
    [/^Team/, 'T1'],
    [/^Key/, 'K1'],
    [/p8 file/, 'made-up key'],
  ] as const) {
    fireEvent.change(await screen.findByLabelText(label), { target: { value: text } });
  }
  await press('Save');
  await isClosed();
  expect(sent.at(-1)?.input).toEqual({
    provider: 'apple',
    client_id: 'com.example',
    secret: { type: 'apple_key', team_id: 'T1', key_id: 'K1', private_key: 'made-up key' },
  });
});

it('adds an address and a room', async () => {
  const answers = { '/api/v1/locations/create': {}, '/api/v1/rooms/create': {} };
  const sent = open('/settings/studios', { ...office, ...answers });
  await press('Add an address');
  await type('Name', 'Second');
  await type('Street and number', '2 Example Street\nFloor 3\n');
  await type('City', 'Miami');
  await type('State or region', 'FL');
  await type('Postal code', '33100');
  await type('Country, two letters', 'us');
  await press('Save');
  await isClosed();
  await press('Add a room');
  await type('Name', 'Red room');
  await type('How many people fit', '6');
  await press('Save');
  await isClosed();
  expect(sent.map(({ input }) => input)).toMatchObject([
    {
      studio_id: 'stu_1',
      name: 'Second',
      address: { country: 'US', lines: ['2 Example Street', 'Floor 3'] },
    },
    { studio_id: 'stu_1', location_id: 'loc_1', name: 'Red room', capacity: 6 },
  ]);
});

it('writes an offer in two languages, and leaves out one without a name', async () => {
  const sent = open(
    '/settings/offer',
    { ...office, '/api/v1/services/change': {}, '/api/v1/services/create': {} },
    { language: 'es' },
  );
  await press('Cambiar');
  await type('Nombre · español', 'Flujo lento');
  await press('Guardar');
  await isClosed();
  await press('Agregar algo que ofreces');
  // One place is usual for a private session, and ten for a class.
  await type('Qué es', 'appointment');
  await type('Nombre · inglés', 'Private hour');
  await press('Guardar');
  await isClosed();
  const [changed, made] = sent.map(({ input }) => input);
  expect(changed).toMatchObject({
    service_id: 'svc_1',
    version: 2,
    copy: { en: { name: 'Slow Flow' }, es: { name: 'Flujo lento' } },
  });
  expect(made).toMatchObject({ kind: 'appointment', minutes: 60, default_capacity: 1 });
  expect(made).toHaveProperty('copy', {
    en: { name: 'Private hour', summary: '', description: '' },
  });
});

const roles = {
  named: [
    { role: 'instructor', permissions: ['schedule.view'] },
    { role: 'manager', permissions: ['schedule.view', 'schedule.edit'] },
    { role: 'owner', permissions: ['schedule.view', 'roles.edit'] },
  ],
  custom: [],
  can_pick: ['schedule.view', 'people.view'],
};
const team = {
  items: [
    {
      person_id: 'per_2',
      given_name: 'Bo',
      family_name: 'Lee',
      roles: [
        {
          role_grant_id: 'rgr_1',
          held: { role: { type: 'named', role: 'instructor' }, studio_id: 'stu_1' },
        },
      ],
    },
  ],
};
const forTeam = { ...office, '/api/v1/roles': roles, '/api/v1/team': team };

it('finds someone and gives them a role in one studio', async () => {
  const cy = { person_id: 'per_3', given_name: 'Cy', family_name: '', email: 'cy@example.com' };
  const sent = open('/team', {
    ...forTeam,
    '/api/v1/people': { items: [cy] },
    '/api/v1/team/give-role': {},
  });
  await press('Give someone a role');
  await type('Name or email', 'cy');
  await press('Search');
  await press('Choose');
  await type('The email they sign in with', 'cy@example.com');
  await type('Role', 'manager');
  await type('Where', 'stu_1');
  const dialog = await screen.findByRole('dialog');
  fireEvent.click(within(dialog).getByRole('button', { name: 'Give someone a role' }));
  await isClosed();
  expect(sent.at(-1)?.input).toEqual({
    person_id: 'per_3',
    role: { type: 'named', role: 'manager' },
    studio_id: 'stu_1',
    email: 'cy@example.com',
  });
});

it('says how to go on with someone who is new', async () => {
  open('/team', { ...forTeam, '/api/v1/people': { items: [] } });
  await press('Give someone a role');
  await type('Name or email', 'dee@example.com');
  await press('Search');
  expect(await screen.findByText(/added as a client first/)).toBeTruthy();
  const link = screen.getByRole('link', { name: 'Go to the clients' });
  expect(link.getAttribute('href')).toBe('/clients');
});

it('asks nobody who works here already for their email', async () => {
  const bo = { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', email: 'bo@example.com' };
  open('/team', { ...forTeam, '/api/v1/people': { items: [bo] } });
  await press('Give someone a role');
  await type('Name or email', 'bo');
  await press('Search');
  await press('Choose');
  expect(await screen.findByLabelText('Role')).toBeTruthy();
  expect(screen.queryByLabelText('The email they sign in with')).toBeNull();
  // An owner begins with one address again.
  await type('Role', 'owner');
  expect(await screen.findByLabelText('The email they sign in with')).toBeTruthy();
});

it('makes a role, takes one away and says what clients read', async () => {
  const sent = open('/team', {
    ...forTeam,
    '/api/v1/roles/create': {},
    '/api/v1/team/take-role': {},
    '/api/v1/instructors/set': {},
  });
  await press('Make a role');
  await type('Name', 'Helper');
  fireEvent.click(await screen.findByLabelText('See clients'));
  await press('Save');
  await isClosed();
  await press('Take it away');
  await press('Change');
  await type('In one or two sentences', 'Teaches slowly.');
  fireEvent.click(await screen.findByLabelText('Clients see this'));
  await press('Save');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([
    { name: 'Helper', permissions: ['people.view'] },
    { role_grant_id: 'rgr_1' },
    {
      person_id: 'per_2',
      position: 0,
      published: true,
      copy: { en: { name: 'Bo', summary: 'Teaches slowly.', description: '' } },
    },
  ]);
});

it('starts to take bookings, once it has said what that means', async () => {
  const merchants = [{ merchant_id: 'mer_1', name: 'Harbour', state: 'setup' }];
  const sent = open('/settings/company', {
    ...office,
    '/api/v1/company': {
      name: 'Harbour',
      default_language: 'en',
      brand: {},
      merchants,
      version: 7,
    },
    '/api/v1/company/go-live': {},
  });
  expect(await screen.findByText('Clients cannot book yet')).toBeTruthy();
  await press('Start to take bookings');
  expect(await screen.findByText(/This cannot be undone/)).toBeTruthy();
  expect(sent).toEqual([]);
  await pressLast('Start to take bookings');
  await waitFor(() => {
    expect(sent).toMatchObject([{ input: { merchant_id: 'mer_1' } }]);
  });
});

it('shows the share of old browsers, and refuses clients only after a second press', async () => {
  const day = { on: '2027-01-05', of: 'client', post_quantum: 60, older: 20, unknown: 3 };
  const sent = open('/settings/sign-in', {
    ...office,
    '/api/v1/browsers': [
      { clients: 'warn', items: [day, { ...day, on: '2027-01-04', older: 0 }] },
      { clients: 'refuse', items: [] },
    ],
    '/api/v1/browsers/set': {},
  });
  const row = (await screen.findByRole('rowheader', { name: 'Clients' })).closest('tr');
  expect(row?.textContent).toBe('Clients12020614.3%');
  await press('Refuse clients too');
  expect(sent).toEqual([]);
  await pressLast('Refuse clients too');
  expect(await screen.findByRole('button', { name: 'Only warn clients' })).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([{ clients: 'refuse' }]);
});
