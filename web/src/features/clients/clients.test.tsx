// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const desk: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'people.view' }, { permission: 'people.edit' }],
};
const line = (id: string, name: string): Schemas['PersonLine'] => ({
  person_id: id,
  given_name: name,
  family_name: 'Moss',
  email: `${name.toLowerCase()}@example.com`,
  phone: null,
  tag_ids: [],
  archived: false,
});
const dee: Schemas['PersonRecord'] = {
  person_id: 'per_5',
  details: {
    given_name: 'Dee',
    family_name: 'Moss',
    pronouns: 'she/her',
    born_on: '1990-06-30',
    language: 'en',
  },
  archived: false,
  is_staff: false,
  contacts: [
    {
      contact_point_id: 'con_1',
      address: { type: 'email', email: 'dee@example.com' },
      main: true,
      signs_in: true,
      kept_closed: false,
    },
    {
      contact_point_id: 'con_2',
      address: { type: 'email', email: 'moss@example.com' },
      main: false,
      signs_in: false,
      kept_closed: false,
    },
  ],
  guardians: [],
  dependents: [
    { person_id: 'per_6', given_name: 'Eli', family_name: 'Moss', can_book: true, can_pay: false },
  ],
  tag_ids: ['tag_1'],
  levels: [{ person_level_id: 'pl_1', client_level_id: 'lev_1', name: 'Gold', last_day: null }],
  version: 5,
};
const answers = {
  '/api/v1/me': desk,
  '/api/v1/people': { items: [line('per_5', 'Dee')], next: null },
  '/api/v1/people/one': dee,
  '/api/v1/tags': {
    items: [
      { tag_id: 'tag_1', name: 'Early bird', color: '#336699' },
      { tag_id: 'tag_2', name: 'New', color: '#336699' },
    ],
  },
  '/api/v1/client-levels': { items: [{ client_level_id: 'lev_1', name: 'Gold' }] },
};

const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
const inputs = (sent: ReturnType<typeof open>) => sent.map(({ input }) => input);

it('lists clients page by page', async () => {
  open('/clients', {
    ...answers,
    '/api/v1/people': { items: [line('per_5', 'Dee')], next: 'per_5' },
    '/api/v1/people?after=per_5': { items: [line('per_7', 'Flo')], next: null },
  });
  expect(await screen.findByRole('link', { name: 'Dee Moss' })).toBeTruthy();
  await press('Show more');
  expect(await screen.findByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Dee Moss' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Show more' })).toBeNull();
});

it('searches, filters by tag and shows everyone again', async () => {
  open('/clients', {
    ...answers,
    '/api/v1/people?search=zed': { items: [], next: null },
    '/api/v1/people?tag_id=tag_2': { items: [line('per_7', 'Flo')], next: null },
  });
  await type('Name, email or the end of a phone number', 'zed');
  await press('Search');
  expect(await screen.findByText('Nobody was found.')).toBeTruthy();
  await type('With the tag', 'tag_2');
  expect(await screen.findByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  await press('Show everyone');
  expect(await screen.findByRole('link', { name: 'Dee Moss' })).toBeTruthy();
});

it('adds a client and opens their page', async () => {
  const sent = open('/clients', { ...answers, '/api/v1/people/create': { person_id: 'per_5' } });
  await press('Add a client');
  await type('First name', 'Dee');
  await type('Email', 'dee@example.com');
  await press('Save');
  expect(await screen.findByRole('heading', { name: 'Dee Moss' })).toBeTruthy();
  expect(inputs(sent)).toMatchObject([
    { details: { given_name: 'Dee', born_on: null }, email: 'dee@example.com', phone: null },
  ]);
});

it('shows a client, and changes their details and contacts', async () => {
  const sent = open('/clients/per_5', {
    ...answers,
    '/api/v1/people/change': {},
    '/api/v1/people/contacts/add': {},
    '/api/v1/people/contacts/make-main': {},
  });
  expect(await screen.findByText('she/her · June 30, 1990 · en')).toBeTruthy();
  expect(screen.getByText('Messages go here · They sign in with it')).toBeTruthy();
  fireEvent.click((await screen.findAllByRole('button', { name: 'Change' }))[0] ?? document.body);
  await type('Pronouns', '');
  await press('Save');
  await isClosed();
  await press('Add a phone number');
  await type('Phone', '+1 305 555 0123');
  await press('Save');
  await isClosed();
  await press('Send messages here');
  await waitFor(() => {
    expect(inputs(sent)).toEqual([
      { person_id: 'per_5', version: 5, details: { ...dee.details, pronouns: '' } },
      { person_id: 'per_5', address: { type: 'phone', phone: '+1 305 555 0123' } },
      { person_id: 'per_5', contact_point_id: 'con_2' },
    ]);
  });
});

it('knows that nobody is born tomorrow, before anything is sent', async () => {
  const sent = open('/clients/per_5', { ...answers, '/api/v1/people/change': {} });
  fireEvent.click((await screen.findAllByRole('button', { name: 'Change' }))[0] ?? document.body);
  await type('Day of birth', '2990-06-30');
  await press('Save');
  expect(await screen.findByText('This day is still to come.')).toBeTruthy();
  await type('Day of birth', '1991-06-30');
  await press('Save');
  await isClosed();
  expect(inputs(sent)).toMatchObject([{ details: { born_on: '1991-06-30' } }]);
});

it('adds someone who looks after them, and changes what a guardian may do', async () => {
  const sent = open('/clients/per_5', {
    ...answers,
    '/api/v1/people': { items: [line('per_7', 'Flo')], next: null },
    '/api/v1/people/guardians/set': {},
  });
  await press('Someone who looks after them');
  await type('Name or email', 'flo');
  await press('Search');
  await press('Choose');
  fireEvent.click(await screen.findByLabelText('May pay for them'));
  await press('Save');
  await isClosed();
  const link = await screen.findByRole('link', { name: 'Looks after Eli Moss' });
  const row = within(link.closest('li') ?? document.body);
  fireEvent.click(row.getByRole('button', { name: 'Change' }));
  fireEvent.click(await screen.findByLabelText('May pay for them'));
  await press('Save');
  await isClosed();
  expect(inputs(sent)).toEqual([
    { guardian_id: 'per_7', dependent_id: 'per_5', can_book: true, can_pay: false },
    { guardian_id: 'per_5', dependent_id: 'per_6', can_book: true, can_pay: true },
  ]);
});

it('tags a client, gives a level and archives them', async () => {
  const sent = open('/clients/per_5', {
    ...answers,
    '/api/v1/people/tags/add': {},
    '/api/v1/people/tags/remove': {},
    '/api/v1/client-levels/give': {},
    '/api/v1/people/archive': {},
  });
  await press('Add a tag');
  await press('Save');
  await isClosed();
  await press('Take off Early bird');
  await press('Give a level');
  await type('Last day it counts', '2027-06-30');
  await press('Save');
  await isClosed();
  await press('Archive this client');
  await waitFor(() => {
    expect(inputs(sent)).toEqual([
      { person_id: 'per_5', tag_id: 'tag_2' },
      { person_id: 'per_5', tag_id: 'tag_1' },
      { person_id: 'per_5', client_level_id: 'lev_1', last_day: '2027-06-30' },
      { person_id: 'per_5' },
    ]);
  });
});

it('lets someone who may only look change nothing', async () => {
  const me = { ...ana, permissions: [{ permission: 'people.view', studio_id: 'stu_1' }] };
  open('/clients/per_5', { ...answers, '/api/v1/me': me });
  expect(await screen.findByText('dee@example.com')).toBeTruthy();
  const buttons = within(screen.getByRole('main'))
    .queryAllByRole('button')
    .map((one) => one.textContent);
  expect(buttons).toEqual(['Show what happened']);
});

it('makes tags and puts levels in order', async () => {
  const levels = ['Member', 'Gold', 'Gem'].map((name, at) => ({
    client_level_id: `lev_${String(at)}`,
    name,
  }));
  const sent = open('/settings/clients', {
    ...answers,
    '/api/v1/me': { ...desk, permissions: [...desk.permissions, { permission: 'company.edit' }] },
    '/api/v1/client-levels': { items: levels },
    '/api/v1/client-levels/order': {},
    '/api/v1/tags/create': {},
  });
  await press('Make a tag');
  await type('Name', 'Friend');
  await press('Save');
  await isClosed();
  const row = within((await screen.findByText('Member')).closest('li') ?? document.body);
  fireEvent.click(row.getByRole('button', { name: 'Move up' }));
  await waitFor(() => {
    expect(inputs(sent)).toEqual([
      { name: 'Friend', color: '#5a626c' },
      { client_level_ids: ['lev_1', 'lev_0', 'lev_2'] },
    ]);
  });
});

it('writes down what a client said about news by email, but not over their own no', async () => {
  const consents = '/api/v1/people/consents';
  const said = (marketing_email: string, evidence: string | null) => ({
    marketing_email,
    evidence,
    at: evidence === null ? null : '2027-01-04T15:00:00Z',
    comes_back_since: evidence === 'staff' ? '2027-01-04T16:00:00Z' : null,
  });
  const sent = open(`/clients/${dee.person_id}`, {
    ...answers,
    [consents]: [
      said('unknown', null),
      said('granted', 'staff'),
      said('refused', 'unsubscribe_link'),
    ],
    [`${consents}/set`]: {},
  });
  await press('They said yes');
  expect(await screen.findByText(/^Written down by the team/)).toBeTruthy();
  expect(screen.getByText(/^News and offers do not arrive at their address/)).toBeTruthy();
  await press('They said no');
  expect(await screen.findByText(/only they can say yes again/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'They said yes' })).toBeNull();
  const { person_id } = dee;
  expect(inputs(sent)).toEqual([
    { person_id, marketing_email: true },
    { person_id, marketing_email: false },
  ]);
});

it('says which email does not open the account, and lets a manager let them in with it', async () => {
  const [first, second] = dee.contacts;
  const late = { ...second, kept_closed: true };
  const manager = { ...desk, permissions: [...desk.permissions, { permission: 'passes.adjust' }] };
  const record = (contacts: unknown[]) => ({ '/api/v1/people/one': { ...dee, contacts } });
  const letIn = 'Let them sign in with it';

  // With one that works, they confirm the other themselves.
  open('/clients/per_5', { ...answers, ...record([first, late]), '/api/v1/me': manager });
  expect(await screen.findAllByText(/until they confirm it/)).toHaveLength(1);
  expect(screen.getByText(/remove it first/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: letIn })).toBeNull();
  cleanup();

  open('/clients/per_5', { ...answers, ...record([late]) });
  expect(await screen.findByText(/until they confirm it/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: letIn })).toBeNull();
  cleanup();

  const sent = open('/clients/per_5', {
    ...answers,
    ...record([late]),
    '/api/v1/me': manager,
    '/api/v1/people/contacts/let-in': {},
  });
  await press(letIn);
  expect(await screen.findByText(/Make sure first that it is them/)).toBeTruthy();
  await press('Let them in');
  await isClosed();
  expect(inputs(sent)).toEqual([{ person_id: 'per_5', contact_point_id: 'con_2' }]);
});
