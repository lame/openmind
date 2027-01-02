// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { office } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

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
    '/api/v1/people?staff=without&at_a_glance=true&after=per_5': {
      items: [line('per_7', 'Flo')],
      next: null,
    },
  });
  expect(await screen.findByRole('link', { name: 'Dee Moss' })).toBeTruthy();
  await press('Show more');
  expect(await screen.findByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Dee Moss' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Show more' })).toBeNull();
});

it('searches, and shows those with a tag, the team, and all clients again', async () => {
  const LIST = '/api/v1/people?';
  const ALL = `${LIST}staff=without&at_a_glance=true`;
  open('/clients', {
    ...answers,
    '/api/v1/people': refused('not_found'),
    [ALL]: { items: [line('per_5', 'Dee')], next: null },
    [`${LIST}search=zed&staff=without&at_a_glance=true`]: { items: [], next: null },
    [`${LIST}tag_id=tag_2&staff=without&at_a_glance=true`]: {
      items: [line('per_7', 'Flo')],
      next: null,
    },
    [`${LIST}staff=only&at_a_glance=false`]: {
      items: [line('per_1', 'Ana')],
      next: null,
    },
  });
  await type('Name, email or phone', 'zed');
  expect(await screen.findByText('Nobody was found.')).toBeTruthy();
  const openOnes = () =>
    within(screen.getByRole('navigation', { name: 'Which clients' }))
      .queryAllByRole('link', { current: 'page' })
      .map((one) => one.textContent);
  expect(openOnes()).toEqual([]);
  const typed = () => screen.getByLabelText<HTMLInputElement>('Name, email or phone').value;
  expect(typed()).toBe('zed');
  const choose = async (name: string) => {
    const choices = await screen.findByRole('navigation', { name: 'Which clients' });
    fireEvent.click(await within(choices).findByRole('link', { name }));
  };
  await choose('New');
  expect(await screen.findByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  expect(typed()).toBe('');
  await choose('Team');
  expect(await screen.findByRole('link', { name: 'Ana Moss' })).toBeTruthy();
  expect(openOnes()).toEqual(['Team']);
  await choose('Clients');
  await waitFor(() => {
    expect(screen.queryByRole('link', { name: 'Ana Moss' })).toBeNull();
  });
  expect(await screen.findByRole('link', { name: 'Dee Moss' })).toBeTruthy();
  expect(openOnes()).toEqual(['Clients']);
});

it('drops what was typed for whoever goes to a group at once', async () => {
  const LIST = '/api/v1/people?';
  open('/clients', {
    ...answers,
    [`${LIST}search=%E7%8E%8B&staff=without&at_a_glance=true`]: {
      items: [line('per_9', 'Wang')],
      next: null,
    },
    [`${LIST}tag_id=tag_2&staff=without&at_a_glance=true`]: {
      items: [line('per_7', 'Flo')],
      next: null,
    },
  });
  const field = () => screen.getByLabelText<HTMLInputElement>('Name, email or phone');
  const pause = () => new Promise((done) => setTimeout(done, 250));
  await screen.findByRole('link', { name: 'New' });
  await type('Name, email or phone', 'dee');
  fireEvent.click(screen.getByRole('link', { name: 'New' }));
  await pause();
  expect(await screen.findByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  expect(field().value).toBe('');
  // One letter finds nobody, but one sign can be a name.
  await type('Name, email or phone', 'b');
  await pause();
  expect(screen.getByRole('link', { name: 'Flo Moss' })).toBeTruthy();
  await type('Name, email or phone', '王');
  expect(await screen.findByRole('link', { name: 'Wang Moss' })).toBeTruthy();
  expect(screen.getByText('1 person found')).toBeTruthy();
});

it('says in each line what they come with, and when they last came', async () => {
  const pass = (left: number | null): Schemas['PassInfo'] => ({
    pass_id: 'pas_1',
    name: { en: 'Ten visits' },
    state: 'active',
    left,
    granted: 10,
    of_membership: false,
    followed: false,
    stopped: false,
  });
  const glanced = (id: string, name: string, glance: Schemas['Glance']) => ({
    ...line(id, name),
    glance,
  });
  open('/clients', {
    ...answers,
    '/api/v1/people': {
      items: [
        glanced('per_5', 'Dee', { passes: [pass(8), pass(null)], last_visit: '2027-01-04' }),
        glanced('per_7', 'Flo', { passes: [] }),
      ],
      next: null,
    },
  });
  expect(await screen.findByText('Ten visits · 8 visits left · and 1 more')).toBeTruthy();
  expect(screen.getByText('Last visit January 4, 2027')).toBeTruthy();
  expect(screen.getByText('No pass to use today')).toBeTruthy();
  expect(screen.getByText('No visit yet')).toBeTruthy();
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
  const sent = open('/clients/per_5?part=about', {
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
  const sent = open('/clients/per_5?part=about', { ...answers, '/api/v1/people/change': {} });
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
  const sent = open('/clients/per_5?part=about', {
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
  const sent = open('/clients/per_5?part=about', {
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
  fireEvent.click(await screen.findByRole('link', { name: 'Account' }));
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
  open('/clients/per_5?part=about', { ...answers, '/api/v1/me': me });
  const buttons = () =>
    within(screen.getByRole('main'))
      .queryAllByRole('button')
      .map((one) => one.textContent);
  // Without the button that the folded tabs would be.
  expect((await screen.findAllByText('dee@example.com')).length).toBe(2);
  expect(buttons()).toEqual([]);
  fireEvent.click(screen.getByRole('link', { name: 'Account' }));
  expect(await screen.findByRole('button', { name: 'Show what happened' })).toBeTruthy();
  expect(buttons()).toEqual(['Show what happened']);
});

it('makes tags and puts levels in order', async () => {
  const levels = ['Member', 'Gold', 'Gem'].map((name, at) => ({
    client_level_id: `lev_${String(at)}`,
    name,
  }));
  const sent = open('/clients/tags', {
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
  const sent = open(`/clients/${dee.person_id}?part=about`, {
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
  open('/clients/per_5?part=about', {
    ...answers,
    ...record([first, late]),
    '/api/v1/me': manager,
  });
  expect(await screen.findAllByText(/until they confirm it/)).toHaveLength(1);
  expect(screen.getByText(/remove it first/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: letIn })).toBeNull();
  cleanup();

  open('/clients/per_5?part=about', { ...answers, ...record([late]) });
  expect(await screen.findByText(/until they confirm it/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: letIn })).toBeNull();
  cleanup();

  const sent = open('/clients/per_5?part=about', {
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

const visit = (id: string, day: string, studio: string): Schemas['Visit'] => ({
  booking_id: id,
  session_id: `ses_${id}`,
  service_id: 'svc_1',
  studio_id: studio,
  when: {
    day,
    time: '09:30',
    starts_at: `${day}T14:30:00Z`,
    ends_at: `${day}T15:30:00Z`,
  },
  time_zone: 'America/New_York',
  attendance: 'in_person',
  state: 'booked',
  payment: 'open',
  session_cancelled: false,
  cancel_until: `${day}T10:30:00Z`,
  can_move: false,
  can_change: false,
});

it('opens on their visits, each with a way to its class for whoever works the desk there', async () => {
  open('/clients/per_5?part=about&part=nothing', {
    ...office,
    ...answers,
    '/api/v1/me': {
      ...desk,
      permissions: [...desk.permissions, { permission: 'bookings.edit', studio_id: 'stu_1' }],
    },
    '/api/v1/people/bookings': {
      coming: [visit('1', '2027-01-06', 'stu_1')],
      past: [visit('2', '2027-01-04', 'stu_2')],
    },
  });
  const coming = await screen.findByRole('region', { name: 'Coming up' });
  const link = await within(coming).findByRole('link', { name: 'Slow Flow' });
  expect(link.getAttribute('href')).toBe('/today?studio=stu_1&day=2027-01-06&session=ses_1');
  const past = screen.getByRole('region', { name: 'Earlier' });
  expect(within(past).getByText(/still to pay/i)).toBeTruthy();
  expect(within(past).queryByRole('link')).toBeNull();
  expect(screen.getByRole('link', { name: 'Visits' }).getAttribute('aria-current')).toBe('page');
  expect(screen.getByRole('link', { name: 'dee@example.com' }).getAttribute('href')).toBe(
    'mailto:dee@example.com',
  );
  expect(document.title).toMatch(/^Visits · Dee Moss/);
});

it('says on top what they owe in every studio, and who works the desk acts there', async () => {
  const none = cents(0);
  const bill = (
    number: number,
    more: Partial<Schemas['OrderInfo']> = {},
  ): Schemas['OrderInfo'] => ({
    at_desk: false,
    time_zone: 'America/New_York',
    currency: 'USD',
    subtotal: cents(2500),
    discount: none,
    tax: none,
    tip: none,
    tip_refunded: none,
    created_at: '2027-01-05T14:00:00Z',
    lines: [],
    payments: [],
    still_booked: 0,
    refunds: [],
    order_id: `ord_${number}`,
    number,
    studio_id: 'stu_1',
    state: 'awaiting_payment',
    buyer_id: 'per_5',
    buyer_name: 'Dee Moss',
    total: cents(2500),
    paid_at: null,
    pay_by: '2027-01-20',
    session_at: '2027-01-04T14:30:00Z',
    ...more,
  });
  const unpaid = [
    bill(1),
    bill(2, { studio_id: 'stu_2', buyer_id: 'per_6', buyer_name: 'Eli Moss' }),
    bill(3),
    bill(4),
  ];
  const works = (studio_id: string, ...rights: Schemas['Permission'][]) => ({
    ...desk,
    permissions: [...desk.permissions, ...rights.map((permission) => ({ permission, studio_id }))],
  });
  const found = {
    person: line('per_5', 'Dee'),
    passes: [],
    bookings: [],
    missing_forms: [],
    to_scan: [],
  };
  const all = {
    ...office,
    ...answers,
    '/api/v1/people/orders': { items: unpaid },
    '/api/v1/desk/find': { items: [found] },
    '/api/v1/people/passes': { items: [] },
  };
  const top = () => screen.findByRole('region', { name: 'At a glance' });
  const me = works('stu_1', 'bookings.edit', 'sales.create');
  open('/clients/per_5?part=notes', { ...all, '/api/v1/me': me });
  expect(await within(await top()).findByText('No pass to use today')).toBeTruthy();
  const links = within(await top()).getAllByRole('link', { name: /^Take the money: / });
  expect(links.map((link) => link.getAttribute('href'))).toEqual([
    '/sales/ord_1',
    '/sales/ord_2',
    '/sales/ord_3',
  ]);
  expect(screen.getAllByText('$25.00 to pay').length).toBe(3);
  expect(screen.getAllByText(/Eli Moss · to be paid by January 20, 2027/).length).toBe(1);
  await press('1 more to pay');
  expect(screen.getAllByText('$25.00 to pay').length).toBe(4);
  cleanup();

  // The address of a record that was joined with theirs shows what they owe too.
  open('/clients/per_9?part=notes', {
    ...all,
    '/api/v1/me': me,
    '/api/v1/people/orders': { items: [] },
    '/api/v1/people/orders?person_id=per_5&unpaid=true': { items: unpaid },
  });
  expect(await within(await top()).findAllByText('$25.00 to pay')).toHaveLength(3);
  cleanup();

  // In a studio that is not theirs, or for someone who was put away, there is nothing to do.
  const dees = { ...dee, archived: true };
  for (const other of [
    { '/api/v1/me': works('stu_9', 'bookings.edit', 'sales.create') },
    { '/api/v1/me': me, '/api/v1/people/one': dees },
  ]) {
    open('/clients/per_5?part=notes', { ...all, ...other });
    expect(await screen.findAllByText('$25.00 to pay')).toBeTruthy();
    expect(screen.queryByText('No pass to use today')).toBeNull();
    cleanup();
  }
});

const pass: Schemas['PassInfo'] = {
  pass_id: 'pas_1',
  name: { en: 'Ten visits' },
  state: 'paused',
  stopped: false,
  left: 6,
  granted: 10,
  from: null,
  until: null,
  of_membership: false,
  followed: false,
};

it('says in the list and on top of their page that a pass is on hold', async () => {
  const glance = { passes: [pass], last_visit: null };
  const mayBook: Schemas['Me'] = {
    ...desk,
    permissions: [...desk.permissions, { permission: 'bookings.edit' }],
  };
  const note = (note_id: string, text: string, pinned: boolean) => ({
    note_id,
    content: { text, audience: 'all_staff', sensitive: false, pinned },
    written_by: 'Ana',
    written_at: '2027-01-01T10:00:00Z',
    may_change: false,
  });
  const booked = ['1', '2', '3'].map((id) => ({
    visit: { ...visit(id, '2027-01-06', 'stu_1'), payment: 'pass' as const },
    check_in_open: false,
  }));
  const person = line('per_5', 'Dee');
  open('/clients', {
    ...office,
    ...answers,
    '/api/v1/me': mayBook,
    '/api/v1/people': { items: [{ ...person, glance }], next: null },
    '/api/v1/people/passes': { items: [pass, { ...pass, pass_id: 'pas_2', left: 0 }] },
    '/api/v1/people/notes': {
      items: [note('not_1', 'Bad left knee', true), note('not_2', 'Likes tea', false)],
      some_hidden: false,
    },
    '/api/v1/desk/find': {
      items: [{ person, passes: [], bookings: booked, missing_forms: [], to_scan: [] }],
    },
  });
  expect(await screen.findByText('Ten visits · 6 visits left · On hold')).toBeTruthy();
  fireEvent.click(screen.getByRole('link', { name: 'Dee Moss' }));
  const top = within(await screen.findByRole('region', { name: 'At a glance' }));
  expect((await top.findByText('On hold')).parentElement?.textContent).toBe(
    'Ten visits · 6 visits left · On hold',
  );
  expect(top.queryByText('No pass to use today')).toBeNull();
  expect(await top.findByText('Bad left knee')).toBeTruthy();
  expect(top.queryByText('Likes tea')).toBeNull();
  expect(top.getAllByRole('button', { name: /^Cancel the booking/ }).length).toBe(2);
  await press('1 more booked');
  expect(top.getAllByRole('button', { name: /^Cancel the booking/ }).length).toBe(3);
});

it('calls someone without a name by how to reach them, and keeps what was typed for a new one', async () => {
  const nameless = { given_name: '', family_name: '' };
  const details = { ...dee.details, ...nameless };
  open('/clients', {
    ...answers,
    '/api/v1/people': { items: [{ ...line('per_5', 'Dee'), ...nameless }], next: null },
    '/api/v1/people/one': { ...dee, details, is_staff: true },
  });
  const link = await screen.findByRole('link', { name: 'dee@example.com' });
  expect(screen.getAllByText('dee@example.com').length).toBe(1);
  await type('Name, email or phone', 'flo moss');
  await screen.findByText('1 person found');
  await press('Add a client');
  expect(screen.getByLabelText<HTMLInputElement>('First name').value).toBe('Flo');
  expect(screen.getByLabelText<HTMLInputElement>('Last name').value).toBe('Moss');
  await press('Cancel');
  fireEvent.click(link);
  expect(await screen.findByRole('heading', { level: 1, name: 'dee@example.com' })).toBeTruthy();
  expect(screen.getByText('Works here')).toBeTruthy();
});
