// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { cents } from '../../domain/cents.ts';
import { manager, office, tuesday } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const ROSTER = '/api/v1/desk/roster';
const desk: Schemas['Me'] = {
  ...manager,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'people.view' },
    { permission: 'bookings.edit' },
  ],
};
const eve: Schemas['RosterLine'] = {
  booking_id: 'bok_1',
  person_id: 'per_5',
  given_name: 'Eve',
  family_name: 'Hill',
  attendance: 'in_person',
  state: 'booked',
  by_themselves: false,
  payment: 'open',
  paid_from: null,
  notes: ['Likes a place near the door'],
  first_visit: true,
  form_missing: true,
  fee: null,
};
const line = (person: string, state: Schemas['RosterLine']['state']): Schemas['RosterLine'] => ({
  ...eve,
  booking_id: `bok_${person}`,
  given_name: person,
  state,
  payment: 'pass',
  notes: [],
  first_visit: false,
  form_missing: false,
  fee: null,
});
const hour: Schemas['OfficeOption'] = {
  version: 1,
  appointment_option_id: 'apo_1',
  option: {
    service_id: 'svc_1',
    product_id: 'prd_1',
    copy: { en: { name: 'One hour', summary: '' } },
    minutes: 60,
    people_max: 1,
    held_at: 'studio',
    before_minutes: 0,
    after_minutes: 0,
    way: 'at_once',
    paid: 'after',
    pay_days: null,
    deposit: null,
    uses: 1,
    position: 0,
    room_ids: [],
    staff: [{ person_id: 'per_2', own_product_id: null }],
  },
};
const FIND = '/api/v1/desk/find';
const visit: Schemas['Visit'] = {
  booking_id: 'bok_1',
  session_id: 'ses_1',
  service_id: 'svc_1',
  studio_id: 'stu_1',
  appointment_option_id: null,
  standing_id: null,
  instructor_id: null,
  when: tuesday.when,
  time_zone: 'America/New_York',
  attendance: 'in_person',
  state: 'booked',
  kept_until: null,
  payment: 'open',
  paid_from: null,
  session_cancelled: false,
  cancel_until: '2027-01-05T02:30:00Z',
  can_move: false,
  can_change: true,
  late: null,
  client_place_id: null,
};
const ten: Schemas['PassInfo'] = {
  pass_id: 'pas_1',
  name: { en: 'Ten classes' },
  state: 'active',
  left: 3,
  granted: 10,
  from: null,
  until: null,
  of_membership: false,
  followed: false,
  stopped: false,
};
const eveHere: Schemas['PersonAtDesk'] = {
  person: {
    person_id: 'per_5',
    given_name: 'Eve',
    family_name: 'Hill',
    email: 'eve@example.com',
    phone: null,
    tag_ids: [],
    archived: false,
  },
  passes: [ten],
  bookings: [{ visit, check_in_open: true }],
  missing_forms: [],
  to_scan: [],
};
const answers = {
  ...office,
  [FIND]: { items: [eveHere] },
  '/api/v1/me': desk,
  '/api/v1/schedule/office': {
    items: [{ ...tuesday, booked: 2, waiting: 1 }],
    time_zone: 'America/New_York',
  },
  '/api/v1/appointments/options/office': { items: [hour] },
  '/api/v1/appointments/requests': { items: [] },
  '/api/v1/appointments/standing': { items: [] },
  '/api/v1/people': { items: [eveHere.person], next: null },
  [ROSTER]: { items: [eve], check_in_open: true },
};
const AT = '/today?session=ses_1';
const EVERY: Schemas['CoverageLine'] = {
  service_id: null,
  service_tag_id: null,
  appointment_option_id: null,
  studio_id: null,
  includes_video: false,
};
const single: Schemas['Offer'] = {
  product_id: 'prd_1',
  merchant_id: 'mer_1',
  terms: { type: 'drop_in', valid: { starts: 'purchase', lasts: { type: 'forever' } } },
  copy: { en: { name: 'One class', summary: '' } },
  coverage: [EVERY],
  currency: 'USD',
  price: cents(2_000),
  new_client_price: null,
  tax_mode: 'exclusive',
  tax_rate_millionths: 0,
};
const mat: Schemas['Offer'] = {
  ...single,
  product_id: 'prd_2',
  terms: { type: 'retail' },
  copy: { en: { name: 'Mat', summary: '' } },
};
const sale: Schemas['OrderInfo'] = {
  order_id: 'ord_1',
  at_desk: true,
  number: 7,
  studio_id: 'stu_1',
  time_zone: 'America/New_York',
  state: 'open',
  buyer_id: 'per_5',
  buyer_name: 'Eve Hill',
  currency: 'USD',
  subtotal: cents(2_000),
  discount: cents(0),
  tax: cents(0),
  tip: cents(0),
  tip_refunded: cents(0),
  total: cents(2_000),
  created_at: '2027-01-05T14:00:00Z',
  paid_at: null,
  lines: [],
  payments: [],
  still_booked: 0,
  refunds: [],
};
const find = async (name: string) => {
  await type('Name, email or phone', name);
  await press('Search');
  await press('Choose');
};
const WHO = 'Who is here? Name, email or phone';
const pick = async (label: string, value: string) => {
  fireEvent.change(await screen.findByLabelText(label), { target: { value } });
};

it('shows the day in order, and who comes', async () => {
  open('/today', answers);
  expect(await screen.findByRole('heading', { name: 'Tuesday, January 5' })).toBeTruthy();
  expect(await screen.findByText('Bo Lee · Blue room · 2 of 10 booked · 1 waiting')).toBeTruthy();
  fireEvent.click(await screen.findByRole('button', { name: /^9:30.*: Who comes$/ }));
  expect(await screen.findByText('Booked · First visit · Still to pay')).toBeTruthy();
  expect(screen.getByText('A form is missing')).toBeTruthy();
  expect(screen.getByText('Likes a place near the door')).toBeTruthy();
  await press('Back to the day');
  await press('Day after');
  expect(await screen.findByRole('heading', { name: 'Wednesday, January 6' })).toBeTruthy();
});

it('does not count a place as booked that is only kept', async () => {
  const kept = { ...tuesday, plan: { ...tuesday.plan, capacity: 1 }, booked: 1, kept: 1 };
  open('/today', {
    ...answers,
    '/api/v1/schedule/office': { items: [kept], time_zone: 'America/New_York' },
  });
  expect(await screen.findByText(/0 of 1 booked · 1 kept until they pay or say yes/)).toBeTruthy();
});

it('checks people in, and takes it back', async () => {
  const there = { items: [{ ...eve, state: 'attended' }], check_in_open: true };
  const sent = open(AT, {
    ...answers,
    [ROSTER]: [answers[ROSTER], there],
    '/api/v1/desk/check-in': {},
    '/api/v1/desk/undo-check-in': {},
  });
  await press('Check in: Eve Hill');
  await press('Not here after all: Eve Hill');
  const input = { studio_id: 'stu_1', booking_id: 'bok_1' };
  expect(sent).toMatchObject([
    { path: '/api/v1/desk/check-in', input },
    { path: '/api/v1/desk/undo-check-in', input },
  ]);
});

it('does what is rarer behind one button', async () => {
  const done = { state: 'cancelled', visit_returned: true, fee: null };
  const fee = { amount: 1_500, currency: 'USD', due_at: '2027-01-06T23:00:00Z' };
  const begun = { ...tuesday, when: { ...tuesday.when, starts_at: '2027-01-05T13:55:00Z' } };
  const sent = open(AT, {
    ...answers,
    '/api/v1/schedule/office': { items: [begun], time_zone: 'America/New_York' },
    [ROSTER]: { items: [eve, { ...line('Flo', 'late_cancelled'), fee }], check_in_open: true },
    '/api/v1/desk/use-pass': {},
    '/api/v1/desk/no-show': done,
    '/api/v1/desk/forgive': done,
    '/api/v1/desk/cancel': done,
  });
  expect(await screen.findByText(/Owes a fee of \$15.00 from .*January 6, 6:00/)).toBeTruthy();
  await press('More: Eve Hill');
  await press('Pay it with a pass');
  await press('More: Eve Hill');
  await press('Did not come');
  await press('More: Flo Hill');
  await press('Let it pass and give the visit back');
  await press('More: Eve Hill');
  fireEvent.click(await screen.findByLabelText(/Give the visit back/));
  await press('Cancel the booking');
  expect(sent.map(({ path }) => path.split('/').at(-1))).toEqual([
    'use-pass',
    'no-show',
    'forgive',
    'cancel',
  ]);
  expect(sent[2]?.input).toMatchObject({ booking_id: 'bok_Flo' });
  expect(sent[3]?.input).toMatchObject({ booking_id: 'bok_1', forgive: true });
});

it('takes a client to another class, and shows both', async () => {
  const at = (time: string) => ({ ...tuesday.when, time, starts_at: `2027-01-05T${time}:00Z` });
  const noon = { ...tuesday, session_id: 'ses_2', booked: 4, when: at('17:00') };
  const items = [
    { ...tuesday, booked: 2 },
    noon,
    { ...noon, session_id: 'ses_3', when: at('18:00') },
    // Over, called off, and private.
    { ...noon, session_id: 'ses_4', when: at('13:00') },
    { ...noon, session_id: 'ses_5', state: 'cancelled' },
    { ...noon, session_id: 'ses_6', appointment_option_id: 'apo_1' },
  ];
  const sent = open(AT, {
    ...answers,
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
    '/api/v1/desk/change': {},
    '/api/v1/desk/late-cost': { late: { loss: 'visit', fee: null } },
  });
  await press('More: Eve Hill');
  const isLate = 'It is too late to cancel for free. The visit is used up.';
  expect(await screen.findByText(isLate)).toBeTruthy();
  await press('Change the class');
  const choice = await screen.findByLabelText<HTMLSelectElement>('New class');
  expect([...choice.options].map(({ value }) => value)).toEqual(['ses_2', 'ses_3']);
  expect(choice.options[0]?.textContent).toMatch(/Slow Flow · 4 of 10 booked/);
  const both = within(screen.getByRole('dialog')).getByRole('status');
  expect(both.textContent).toMatch(
    /^NowSlow Flow, .*9:30\sAMNewSlow Flow, .*January 5, 12:00\sPM$/,
  );
  await pick('New class', 'ses_3');
  expect(both.textContent).toMatch(/NewSlow Flow, .*January 5, 1:00\sPM$/);
  expect(await screen.findByText(isLate)).toBeTruthy();
  fireEvent.click(screen.getByLabelText(/It costs them nothing/));
  await press('Change the class');
  expect(sent).toMatchObject([
    {
      path: '/api/v1/desk/change',
      input: { studio_id: 'stu_1', booking_id: 'bok_1', session_id: 'ses_3', forgive: true },
    },
  ]);
});

it('says when a day has no other class to change to', async () => {
  open(AT, answers);
  await press('More: Eve Hill');
  await press('Change the class');
  expect(await screen.findByText('There is no other class on this day.')).toBeTruthy();
  await press('Something else');
  expect(await screen.findByRole('button', { name: 'Cancel the booking' })).toBeTruthy();
  expect(document.activeElement).toBe(screen.getByRole('group', { name: 'More' }));
});

it('books someone into a class with one press, also when it is full', async () => {
  const sent = open(AT, {
    ...answers,
    '/api/v1/desk/book': [
      refused('session_full'),
      { booking_id: 'bok_2', state: 'booked', kept_until: null },
    ],
  });
  await press('Book someone');
  await type('Name, email or phone', 'Eve');
  await press(/^Book: Eve Hill, 9:30.*Slow Flow$/);
  expect(await screen.findByText('Every place is taken.')).toBeTruthy();
  await press(/^Add a place: Eve Hill/);
  await vi.waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(sent).toMatchObject([
    { input: { person_id: 'per_5', pays_at_desk: false, when_full: 'refuse' } },
    { input: { when_full: 'add_place' } },
  ]);
});

it('checks the only one who fits in with Enter', async () => {
  const sent = open('/today', { ...answers, '/api/v1/desk/check-in': {} });
  await type(WHO, 'eve');
  expect(await screen.findByText(/Ten classes · 3 visits left/)).toBeTruthy();
  const line = screen.getByLabelText<HTMLInputElement>(WHO);
  fireEvent.keyDown(line, { key: 'Enter' });
  expect(await screen.findByText(/^Eve Hill is here: 9:30.*Slow Flow$/)).toBeTruthy();
  expect(line.value).toBe('');
  expect(document.activeElement).toBe(line);
  expect(sent).toMatchObject([
    { path: '/api/v1/desk/check-in', input: { studio_id: 'stu_1', booking_id: 'bok_1' } },
  ]);
});

it('goes to the first of several with Enter, and checks nobody in', async () => {
  const ivy = { ...eveHere, person: { ...eveHere.person, person_id: 'per_6', given_name: 'Ivy' } };
  const sent = open('/today', { ...answers, [FIND]: { items: [eveHere, ivy] } });
  await type(WHO, 'hill');
  const first = await screen.findByRole('button', { name: /^Check in: Eve Hill/ });
  fireEvent.keyDown(screen.getByLabelText(WHO), { key: 'Enter' });
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(first);
  });
  expect(sent).toEqual([]);
});

it('checks nobody in with Enter for what is only in the evening', async () => {
  const when = { ...visit.when, time: '19:00', starts_at: '2027-01-06T00:00:00Z' };
  const late = { visit: { ...visit, when }, check_in_open: true };
  const sent = open('/today', {
    ...answers,
    [FIND]: { items: [{ ...eveHere, bookings: [late] }] },
  });
  await type(WHO, 'eve');
  const first = await screen.findByRole('button', { name: /^Check in: Eve Hill, 7:00/ });
  fireEvent.keyDown(screen.getByLabelText(WHO), { key: 'Enter' });
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(first);
  });
  expect(sent).toEqual([]);
});

it('writes down who is new with what was typed, and opens them', async () => {
  const may = [...desk.permissions, { permission: 'people.edit' as const }];
  const sent = open('/today', {
    ...answers,
    '/api/v1/me': { ...desk, permissions: may },
    [FIND]: { items: [] },
    [`${FIND}?studio_id=stu_1&person_id=per_5`]: {
      items: [{ ...eveHere, passes: [], bookings: [] }],
    },
    '/api/v1/people/passes': { items: [] },
    '/api/v1/people/create': { person_id: 'per_5' },
    '/api/v1/desk/book': { booking_id: 'bok_2', state: 'booked', kept_until: null },
    '/api/v1/desk/check-in': {},
  });
  await type(WHO, 'eve hill');
  await press('Add eve hill as a new client');
  expect(screen.getByLabelText<HTMLInputElement>('First name').value).toBe('Eve');
  await press('Save');
  expect(await screen.findByRole('heading', { name: 'Eve Hill' })).toBeTruthy();
  expect(await screen.findByText('No pass to use today')).toBeTruthy();
  await press(/^Book and check in: Eve Hill, 9:30/);
  expect(await screen.findByText(/^Eve Hill is here: 9:30/)).toBeTruthy();
  expect(sent.map(({ path }) => path.split('/').at(-1))).toEqual(['create', 'book', 'check-in']);
  expect(sent[0]?.input).toMatchObject({
    details: { given_name: 'Eve', family_name: 'Hill' },
    email: null,
  });
  expect(sent[2]?.input).toMatchObject({ booking_id: 'bok_2' });
});

it('shows one person with what is to do for them', async () => {
  const waiver = {
    form_id: 'frm_1',
    edition: 2,
    kind: 'waiver',
    title: { en: 'Waiver' },
    before: '2027-01-05T14:30:00Z',
  } as const;
  const sent = open('/today?person=per_5', {
    ...answers,
    [FIND]: { items: [{ ...eveHere, missing_forms: [waiver] }] },
    '/api/v1/people/forms/on-paper': {},
    '/api/v1/desk/use-pass': {},
  });
  await press('Scan the paper: Waiver');
  await press('Scan later: Waiver');
  await press(/^Take payment: 9:30.*Slow Flow$/);
  await press('Use a visit of their pass');
  expect(sent).toMatchObject([
    { input: { form_id: 'frm_1', edition: 2, person_id: 'per_5' } },
    { input: { booking_id: 'bok_1', pass_id: null } },
  ]);
});

it('sells one thing for a booking, takes the money, and uses it', async () => {
  const may = [...desk.permissions, { permission: 'sales.create' as const }];
  const sent = open(AT, {
    ...answers,
    '/api/v1/me': { ...desk, permissions: may },
    '/api/v1/desk/products': { items: [single, mat] },
    '/api/v1/desk/readers': { items: [] },
    '/api/v1/desk/sale/start': sale,
    '/api/v1/desk/sale/pay': { ...sale, state: 'paid' },
    '/api/v1/desk/use-pass': {},
  });
  await press('Take payment: Eve Hill');
  expect(await screen.findByRole('button', { name: '$20.00: One class' })).toBeTruthy();
  expect(screen.queryByText('Mat')).toBeNull();
  await press('$20.00: One class');
  await press('Cash');
  await vi.waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(sent).toMatchObject([
    { input: { buyer_id: 'per_5', lines: [{ product_id: 'prd_1', quantity: 1 }] } },
    { input: { order_id: 'ord_1', payments: [{ with: 'cash', amount: 2_000 }] } },
    { input: { booking_id: 'bok_1', pass_id: null } },
  ]);
});

const sells = {
  '/api/v1/me': {
    ...desk,
    permissions: [...desk.permissions, { permission: 'sales.create' as const }],
  },
  '/api/v1/desk/readers': { items: [] },
  '/api/v1/desk/sale/start': sale,
  '/api/v1/desk/sale/pay': { ...sale, state: 'paid' },
};

it('offers for a visit only what may pay for it', async () => {
  const named = (name: string, line: Partial<Schemas['CoverageLine']>): Schemas['Offer'] => ({
    ...single,
    product_id: `prd_${name}`,
    copy: { en: { name, summary: '' } },
    coverage: [{ ...EVERY, ...line }],
  });
  open(AT, {
    ...answers,
    ...sells,
    '/api/v1/desk/products': {
      items: [
        single,
        named('Here', { service_id: 'svc_1' }),
        named('Tagged', { service_tag_id: 'tag_1' }),
        named('Another', { service_id: 'svc_2' }),
        named('Elsewhere', { studio_id: 'stu_2' }),
        named('Private', { appointment_option_id: 'apo_1' }),
      ],
    },
  });
  await press('Take payment: Eve Hill');
  const offered = await screen.findAllByRole('button', { name: /^\$20\.00: / });
  expect(offered.map((one) => one.getAttribute('aria-label'))).toEqual([
    '$20.00: One class',
    '$20.00: Here',
    '$20.00: Tagged',
  ]);
});

it('says what each pass is for when it is sold for no visit', async () => {
  const alone: Schemas['Offer'] = {
    ...single,
    product_id: 'prd_alone',
    copy: { en: { name: 'Alone', summary: '' } },
    coverage: [{ ...EVERY, appointment_option_id: 'apo_1' }],
  };
  open('/today?person=per_5', {
    ...answers,
    ...sells,
    [FIND]: { items: [eveHere] },
    '/api/v1/desk/products': { items: [single, alone] },
  });
  await press('Sell a pass or product: Eve Hill');
  expect(await screen.findByText('For classes, not for private sessions')).toBeTruthy();
  expect(screen.getByText('Only for private sessions')).toBeTruthy();
});

it('never asks for money again when what was paid does not fit the visit', async () => {
  open(AT, {
    ...answers,
    ...sells,
    '/api/v1/desk/products': { items: [single] },
    '/api/v1/desk/use-pass': refused('no_usable_pass'),
  });
  await press('Take payment: Eve Hill');
  await press('$20.00: One class');
  await press('Cash');
  expect(await screen.findByText('It is paid, but not yet used for this visit.')).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Cash' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Use it now' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
});

it('keeps a sale open when the class ends and the next one is due', async () => {
  const when = {
    ...tuesday.when,
    time: '12:00',
    starts_at: '2027-01-05T17:00:00Z',
    ends_at: '2027-01-05T18:00:00Z',
  };
  const noon = { ...tuesday, session_id: 'ses_2', when };
  const items = [tuesday, noon];
  vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
  let at = '2027-01-05T14:45:00Z';
  const answered = {
    ...answers,
    ...sells,
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
    '/api/v1/desk/products': { items: [single] },
    '/api/v1/desk/use-pass': {},
  };
  open('/today', answered, { now: () => new Date(at) });
  await press('Take payment: Eve Hill');
  at = '2027-01-05T16:45:00Z';
  await press('$20.00: One class');
  expect(await screen.findByRole('button', { name: 'Cash' })).toBeTruthy();
  // Once nothing is open, the next class takes its place.
  await press('Cash');
  await vi.waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  act(() => {
    vi.advanceTimersByTime(30_000);
  });
  expect(screen.getByRole('button', { name: /^12:00/ }).getAttribute('aria-pressed')).toBe('true');
  vi.useRealTimers();
});

it('stays open while the card reader waits for a card, and then uses what was paid', async () => {
  const waits = {
    payment_id: 'rdp_1',
    reader_name: 'Front',
    state: 'needs_client',
    is_open: true,
    failure: null,
  };
  const at = { order: { ...sale, state: 'awaiting_payment' }, payment: waits };
  const paid = {
    order: { ...sale, state: 'paid' },
    payment: { ...waits, state: 'succeeded', is_open: false },
  };
  const sent = open(AT, {
    ...answers,
    ...sells,
    '/api/v1/desk/readers': { items: [{ reader_id: 'rdr_1', name: 'Front' }] },
    '/api/v1/desk/reader/pay': at,
    '/api/v1/desk/reader/check': [at, paid, paid],
    '/api/v1/desk/products': { items: [single] },
    '/api/v1/desk/use-pass': {},
  });
  await press('Take payment: Eve Hill');
  await press('$20.00: One class');
  await press('Ask for a card, $20.00');
  expect(await screen.findByRole('button', { name: 'Stop asking for a card' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Close' })).toBeNull();
  await vi.waitFor(
    () => {
      expect(sent.at(-1)?.path).toBe('/api/v1/desk/use-pass');
    },
    { timeout: 8_000 },
  );
});

it('checks nobody in with Enter for a later class who is here already', async () => {
  const here = { visit: { ...visit, state: 'attended' as const }, check_in_open: true };
  const when = {
    ...visit.when,
    time: '11:00',
    starts_at: '2027-01-05T16:00:00Z',
    ends_at: '2027-01-05T17:00:00Z',
  };
  const later = { visit: { ...visit, booking_id: 'bok_2', when }, check_in_open: true };
  const found = { ...eveHere, bookings: [here, later] };
  const sent = open('/today', { ...answers, [FIND]: { items: [found] } });
  await type(WHO, 'eve');
  const first = await screen.findByRole('button', { name: /^Check in: Eve Hill, 11:00/ });
  fireEvent.keyDown(screen.getByLabelText(WHO), { key: 'Enter' });
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(first);
  });
  expect(sent).toEqual([]);
});

it('can be closed again once nobody can say when the reader is done', async () => {
  const last = {
    payment_id: 'rdp_1',
    reader_name: 'Front',
    state: 'needs_client',
    is_open: true,
    failure: null,
  };
  const waits = { order: { ...sale, state: 'awaiting_payment' }, payment: last };
  const stopping = { ...waits, payment: { ...last, state: 'cancelling' } };
  open(AT, {
    ...answers,
    ...sells,
    '/api/v1/desk/readers': { items: [{ reader_id: 'rdr_1', name: 'Front' }] },
    '/api/v1/desk/reader/pay': waits,
    '/api/v1/desk/reader/check': waits,
    '/api/v1/desk/reader/stop': stopping,
    '/api/v1/desk/products': { items: [single] },
  });
  await press('Take payment: Eve Hill');
  await press('$20.00: One class');
  await press('Ask for a card, $20.00');
  const stop = await screen.findByRole('button', { name: 'Stop asking for a card' });
  expect(screen.queryByRole('button', { name: 'Close' })).toBeNull();
  fireEvent.click(stop);
  expect(await screen.findByRole('button', { name: 'Close' })).toBeTruthy();
});

it('checks nobody in with Enter who has two classes soon', async () => {
  const when = {
    ...visit.when,
    time: '11:00',
    starts_at: '2027-01-05T16:00:00Z',
    ends_at: '2027-01-05T17:00:00Z',
  };
  const second = { visit: { ...visit, booking_id: 'bok_2', when }, check_in_open: true };
  const both = { ...eveHere, bookings: [...eveHere.bookings, second] };
  const sent = open('/today', { ...answers, [FIND]: { items: [both] } });
  await type(WHO, 'eve');
  const first = await screen.findByRole('button', { name: /^Check in: Eve Hill, 9:30/ });
  fireEvent.keyDown(screen.getByLabelText(WHO), { key: 'Enter' });
  await vi.waitFor(() => {
    expect(document.activeElement).toBe(first);
  });
  expect(sent).toEqual([]);
});

it('shows no other class for an address that names one they do not see', async () => {
  open('/today?session=ses_9', answers);
  expect(await screen.findByRole('button', { name: /^9:30.*Who comes$/ })).toBeTruthy();
  expect(screen.queryByText('Eve Hill')).toBeNull();
});

it('shows an instructor only their own sessions, and nothing of the desk', async () => {
  const bo: Schemas['Me'] = {
    ...ana,
    person_id: 'per_2',
    permissions: [{ permission: 'schedule.view' }],
  };
  open(AT, { ...answers, '/api/v1/me': bo });
  expect(await screen.findByRole('button', { name: 'Check in: Eve Hill' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /More/ })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Book someone' })).toBeNull();
  cleanup();
  open('/today', { ...answers, '/api/v1/me': { ...bo, person_id: 'per_3' } });
  expect(await screen.findByText('You have no sessions on this day.')).toBeTruthy();
});

it('shows where a home visit is only when asked, and moves it', async () => {
  const visit = { ...tuesday, appointment_option_id: 'apo_1', client_place_id: 'cpl_1' };
  const sent = open(AT, {
    ...answers,
    '/api/v1/schedule/office': { items: [visit], time_zone: 'America/New_York' },
    '/api/v1/appointments/address': { label: 'Home', address: '1 Example Street' },
    '/api/v1/appointments/move-for-client': {},
  });
  expect(await screen.findByRole('heading', { name: 'Slow Flow, One hour' })).toBeTruthy();
  expect(screen.queryByText('1 Example Street')).toBeNull();
  await press('Show the address');
  expect(await screen.findByText('1 Example Street')).toBeTruthy();
  await press('Close');
  await press('More: Eve Hill');
  const both = within(screen.getByRole('dialog')).getByRole('status');
  expect(both.textContent).toBe('');
  await type('Time', '14:00');
  expect(both.textContent).toMatch(/^Now.*January 5, 9:30\sAMNew.*January 5, 2:00\sPM$/);
  await press('Move it');
  expect(sent).toMatchObject([
    {
      input: { booking_id: 'bok_1', starts_at: '2027-01-05T19:00:00.000Z', instructor_id: 'per_2' },
    },
  ]);
});

const request: Schemas['RequestInfo'] = {
  request_id: 'apr_1',
  studio_id: 'stu_1',
  appointment_option_id: 'apo_1',
  instructor_id: null,
  times: ['2027-01-06T14:00:00Z'],
  message: 'Mornings are best',
  state: 'new',
  offer: null,
  note: '',
  asked_at: '2027-01-04T14:00:00Z',
  expires_at: '2027-01-07T14:00:00Z',
  version: 1,
  client_place_id: null,
};
const asked = (one: Partial<Schemas['RequestInfo']> = {}): Schemas['OpenRequests'] => ({
  items: [
    { person_id: 'per_5', given_name: 'Eve', family_name: 'Hill', request: { ...request, ...one } },
  ],
});
const ANSWER = '/api/v1/appointments/requests/answer';

it('lets an instructor offer only their own time, and says when a request ran out', async () => {
  const both = {
    ...hour,
    option: {
      ...hour.option,
      staff: [
        { person_id: 'per_2', own_product_id: null },
        { person_id: 'per_3', own_product_id: null },
      ],
    },
  };
  const sent = open('/private', {
    ...answers,
    '/api/v1/me': { ...ana, person_id: 'per_3', permissions: [{ permission: 'schedule.view' }] },
    '/api/v1/instructors/staff': {
      items: [
        { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: true },
        { person_id: 'per_3', given_name: 'Cy', family_name: 'Fox', published: true },
      ],
    },
    '/api/v1/appointments/options/office': { items: [both] },
    '/api/v1/appointments/requests': asked({
      state: 'expired',
      times: ['2027-01-04T14:00:00Z'],
      expires_at: '2027-01-05T13:00:00Z',
    }),
    [ANSWER]: {},
  });
  expect(await screen.findByText(/It ran out on Tuesday, January 5, 8:00/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Say no: Eve Hill' })).toBeNull();
  await press('Offer a time: Eve Hill');
  // The time that was wished is over, so there is a new one to type.
  await type('At what time', '');
  await press('Send');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  expect(sent).toEqual([]);
  await type('At what time', '16:00');
  await press('Send');
  expect(sent).toMatchObject([
    { input: { answer: { instructor_id: 'per_3', starts_at: '2027-01-06T21:00:00.000Z' } } },
  ]);
});

it('answers a request with the time that was wished, with another, or with a no', async () => {
  const sent = open('/private', {
    ...answers,
    '/api/v1/appointments/requests': asked(),
    [ANSWER]: {},
  });
  expect(await screen.findByText('“Mornings are best”')).toBeTruthy();
  await press('Offer a time: Eve Hill');
  expect(screen.queryByLabelText('Day')).toBeNull();
  await type('A line for them', 'See you then');
  await press('Send');
  await press('Offer a time: Eve Hill');
  await pick('Time', '');
  await type('Day', '2027-01-08');
  await type('At what time', '16:00');
  await press('Send');
  await press('Say no: Eve Hill');
  await press('Say no');
  expect(sent.map(({ input }) => input)).toMatchObject([
    {
      answer: { type: 'offer', starts_at: '2027-01-06T14:00:00Z', instructor_id: 'per_2' },
      note: 'See you then',
    },
    { answer: { type: 'offer', starts_at: '2027-01-08T21:00:00.000Z' } },
    { answer: { type: 'decline' } },
  ]);
});

it('books a private session for someone at their home', async () => {
  const atHome = { ...hour, option: { ...hour.option, held_at: 'client' } };
  const sent = open('/private', {
    ...answers,
    '/api/v1/appointments/options/office': { items: [atHome] },
    '/api/v1/people/places': {
      items: [{ client_place_id: 'cpl_1', label: 'Home', travel_minutes: 20 }],
    },
    '/api/v1/appointments/book-for-client': { booking_id: 'b', state: 'booked', kept_until: null },
  });
  await press('Book a private session');
  await find('Eve');
  await screen.findByLabelText('Where');
  const [, submit] = await screen.findAllByRole('button', { name: 'Book a private session' });
  if (submit !== undefined) {
    fireEvent.click(submit);
  }
  await screen.findByText('Nobody waits for an answer.');
  expect(sent).toMatchObject([
    {
      input: {
        person_id: 'per_5',
        appointment_option_id: 'apo_1',
        instructor_id: 'per_2',
        client_place_id: 'cpl_1',
        starts_at: '2027-01-06T14:00:00.000Z',
      },
    },
  ]);
});

it('starts a standing time, says which days were not free, and ends one', async () => {
  const standing: Schemas['StandingTimeInfo'] = {
    standing_id: 'std_1',
    studio_id: 'stu_1',
    appointment_option_id: 'apo_1',
    person_id: 'per_5',
    given_name: 'Eve',
    family_name: 'Hill',
    instructor_id: 'per_2',
    client_place_id: null,
    weekday: 'friday',
    time: '09:00',
    time_zone: 'America/New_York',
    every_weeks: 2,
    from: '2027-01-01',
    until: null,
    version: 4,
  };
  const sent = open('/private', {
    ...answers,
    '/api/v1/appointments/standing': { items: [standing] },
    '/api/v1/appointments/standing/start': {
      standing_id: 'std_2',
      sessions: 7,
      not_free: ['2027-01-13'],
    },
    '/api/v1/appointments/standing/end': {},
  });
  expect(
    await screen.findByText(/Every Friday, every 2 weeks, 9:00\sAM.*with Bo Lee/),
  ).toBeTruthy();
  await press('Start a standing time');
  await find('Eve');
  await press('Start');
  expect(
    await screen.findByText(/7 sessions are booked.*not free: Wednesday, January 13/),
  ).toBeTruthy();
  await press('Close');
  await press('End it: Eve Hill');
  await press('End it');
  expect(sent).toMatchObject([
    {
      input: { person_id: 'per_5', from: '2027-01-06', time: '09:00', every_weeks: 1, until: null },
    },
    { input: { standing_id: 'std_1', last_day: '2027-01-05', version: 4 } },
  ]);
});

it('sets the hours in which someone can be booked, and keeps the others', async () => {
  const monday = {
    on: { type: 'every', weekday: 'monday' },
    from: '09:00',
    until: '12:00',
    open: true,
  };
  const over = {
    on: { type: 'only', day: '2026-12-01' },
    from: '09:00',
    until: '10:00',
    open: false,
  };
  const SET = '/api/v1/appointments/hours/set';
  const sent = open('/private', {
    ...answers,
    '/api/v1/me': { ...ana, person_id: 'per_2', permissions: [{ permission: 'schedule.view' }] },
    '/api/v1/appointments/hours': {
      hours: [monday, over],
      hours_version: 7,
      rules_version: 8,
      rules: {
        notice_minutes: 720,
        days_ahead: 60,
        start_every_minutes: 30,
        most_a_day: null,
        gap_minutes: 0,
        new_clients: 'at_once',
      },
    },
    [SET]: {},
    '/api/v1/appointments/rules/set': {},
  });
  await press('Add hours');
  await press('Save');
  expect(await screen.findByText('This is missing.')).toBeTruthy();
  fireEvent.click(await screen.findByLabelText('Friday'));
  await press('Save');
  await press('Add hours');
  await pick('When', 'once');
  await type('Day', '2027-01-11');
  await pick('What it means', 'no');
  await press('Save');
  await press('How they are booked');
  await type('How many days ahead', '30');
  await press('Save');
  fireEvent.click(await screen.findByRole('button', { name: /^Remove: Every Monday/ }));
  expect(sent.map(({ input }) => input)).toMatchObject([
    {
      version: 7,
      hours: [monday, { on: { weekday: 'friday' }, from: '09:00', until: '17:00', open: true }],
    },
    { hours: [monday, { on: { type: 'only', day: '2027-01-11' }, open: false }] },
    {
      version: 8,
      person_id: 'per_2',
      rules: { days_ahead: 30, notice_minutes: 720, most_a_day: null },
    },
    { version: 7, hours: [over] },
  ]);
});

it('says whose hours they are to someone who plans for the only one who gives them', async () => {
  open('/private', {
    ...answers,
    '/api/v1/me': {
      ...ana,
      permissions: [{ permission: 'schedule.view' }, { permission: 'schedule.edit' }],
    },
  });
  expect(await screen.findByText('Hours of Bo Lee')).toBeTruthy();
});

it('gives an instructor the notes about the people in their class', async () => {
  open(AT, {
    ...answers,
    '/api/v1/me': {
      ...desk,
      person_id: 'per_2',
      permissions: [{ permission: 'schedule.view' }],
    },
    '/api/v1/people/notes?studio_id=stu_1&person_id=per_5': { items: [], some_hidden: false },
  });
  await press('Notes about Eve Hill');
  expect(await screen.findByText('Nothing is written down yet.')).toBeTruthy();
});

it('says after the check-in too that a form is missing, and leads to it', async () => {
  const waiver = {
    form_id: 'frm_1',
    edition: 2,
    kind: 'waiver',
    title: { en: 'Waiver' },
    before: '2027-01-05T14:30:00Z',
  } as const;
  open('/today', {
    ...answers,
    [FIND]: { items: [{ ...eveHere, missing_forms: [waiver] }] },
    '/api/v1/desk/check-in': {},
  });
  await type(WHO, 'eve');
  expect(await screen.findByText('A form is missing')).toBeTruthy();
  fireEvent.keyDown(screen.getByLabelText(WHO), { key: 'Enter' });
  expect(await screen.findByText(/^Eve Hill is here: 9:30/)).toBeTruthy();
  expect(screen.getAllByText('A form is missing').length).toBeGreaterThan(0);
  await press(/^Open: Eve Hill$/);
  expect(await screen.findByRole('button', { name: 'Scan the paper: Waiver' })).toBeTruthy();
  expect(screen.queryByText(/^Eve Hill is here/)).toBeNull();
});

it('offers no membership for a visit of an earlier day', async () => {
  const month: Schemas['Offer'] = {
    ...single,
    product_id: 'prd_3',
    copy: { en: { name: 'Every day', summary: '' } },
    terms: {
      type: 'membership',
      every: { type: 'months', count: 1 },
      uses: { type: 'unlimited' },
      sign_up_fee: cents(0),
      commitment: null,
      freeze: { type: 'never' },
      rollover: null,
    },
  };
  const sells = [...desk.permissions, { permission: 'sales.create' as const }];
  const show = async (day: string) => {
    open(`/today?day=${day}&session=ses_1`, {
      ...answers,
      '/api/v1/me': { ...desk, permissions: sells },
      '/api/v1/schedule/office': {
        items: [{ ...tuesday, when: { ...tuesday.when, day } }],
        time_zone: 'America/New_York',
      },
      '/api/v1/desk/products': { items: [single, month] },
    });
    await press('Take payment: Eve Hill');
    await screen.findByRole('button', { name: /: One class$/ });
  };
  await show('2027-01-04');
  expect(screen.queryByRole('button', { name: /: Every day$/ })).toBeNull();
  cleanup();
  await show('2027-01-05');
  expect(screen.getByRole('button', { name: /: Every day$/ })).toBeTruthy();
});
