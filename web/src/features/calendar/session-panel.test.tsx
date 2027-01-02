// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { office, plan, tuesday } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

type Session = Schemas['OfficeSession'];
type RosterLine = Schemas['RosterLine'];

const session = (session_id: string, changes: Partial<Session> = {}): Session => ({
  ...tuesday,
  session_id,
  ...changes,
});

const at = (session_id: string, day: string, time: string, instructor = 'per_2'): Session =>
  session(session_id, {
    when: { day, time, starts_at: `${day}T16:00:00Z`, ends_at: `${day}T17:00:00Z` },
    plan: { ...plan, time, instructor_id: instructor },
  });

const withOffice = (items: readonly Session[], extra: object = {}) => ({
  ...office,
  '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  ...extra,
});

const staffBoth = {
  items: [
    { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false },
    { person_id: 'per_3', given_name: 'Ana', family_name: 'Ruiz', published: false },
  ],
};

const eve: RosterLine = {
  booking_id: 'bok_1',
  by_themselves: false,
  person_id: 'per_5',
  given_name: 'Eve',
  family_name: 'Hill',
  attendance: 'in_person',
  state: 'booked',
  payment: 'open',
  paid_from: null,
  notes: [],
  first_visit: false,
  form_missing: false,
  fee: null,
};

const roster = (items: readonly RosterLine[], check_in_open = true) => ({
  items,
  check_in_open,
});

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
  passes: [],
  bookings: [],
  missing_forms: [],
  to_scan: [],
};

const owner: Schemas['Me'] = {
  ...ana,
  person_id: 'per_1',
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'schedule.edit' },
    { permission: 'bookings.edit' },
    { permission: 'people.view' },
  ],
};

const desk: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'bookings.edit' },
    { permission: 'people.view' },
  ],
};

const instructor = (person_id: string): Schemas['Me'] => ({
  ...ana,
  person_id,
  permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }],
});

const pressCard = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /^9:30 Slow Flow/ }));
};

const panel = () => screen.getByRole('complementary', { name: 'Slow Flow' });

it('opens the panel by a press, gives the title the focus, and Escape closes it back to the card', async () => {
  open('/calendar', office);
  await pressCard();
  const title = await screen.findByRole('heading', { level: 2, name: 'Slow Flow' });
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  await waitFor(() => {
    expect(document.activeElement).toBe(title);
  });
  // A press on the open one again leaves it open.
  fireEvent.click(screen.getByRole('button', { name: /^9:30 Slow Flow/ }));
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  fireEvent.keyDown(title, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /^9:30 Slow Flow/ }));
  });
});

it('opens a session named in the address, and opens nothing for one that is not there', async () => {
  open('/calendar?session=ses_1', office);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
  cleanup();
  open('/calendar?session=ses_unknown', office);
  await screen.findByRole('button', { name: /^9:30 Slow Flow/ });
  expect(screen.queryByRole('complementary')).toBeNull();
  expect(screen.queryByRole('alert')).toBeNull();
});

it('steps to the session before and after in time, with the filter on, and is off at the ends', async () => {
  const ana = at('ses_2', '2027-01-05', '11:00', 'per_3');
  const next = at('ses_3', '2027-01-06', '10:00', 'per_2');
  open(
    '/calendar?view=week&day=2027-01-04&session=ses_1&teacher=per_2',
    withOffice([next, ana, tuesday], { '/api/v1/instructors/staff': staffBoth }),
  );
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  const before = screen.getByRole('button', { name: 'The one before' });
  const after = screen.getByRole('button', { name: 'The one after' });
  expect(before.getAttribute('aria-disabled')).toBe('true');
  expect(after.getAttribute('aria-disabled')).toBeNull();
  after.focus();
  fireEvent.click(after);
  expect(
    await within(await screen.findByRole('complementary')).findByText(/Wednesday, January 6/),
  ).toBeTruthy();
  await waitFor(() => {
    expect(document.activeElement).toBe(after);
  });
  expect(within(panel()).getByRole('status').textContent).toBe('Slow Flow');
  expect(after.getAttribute('aria-disabled')).toBe('true');
  expect(before.getAttribute('aria-disabled')).toBeNull();
});

it('keeps the open session when a filter hides it, and the filter stays', async () => {
  const ana = at('ses_2', '2027-01-05', '11:00', 'per_3');
  open(
    '/calendar?view=week&day=2027-01-04&session=ses_1&teacher=per_3',
    withOffice([tuesday, ana], { '/api/v1/instructors/staff': staffBoth }),
  );
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Filter (1)' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'The one before' }).getAttribute('aria-disabled')).toBe(
    'true',
  );
  expect(screen.getByRole('button', { name: 'The one after' }).getAttribute('aria-disabled')).toBe(
    'true',
  );
});

it('does not close by Escape while a dialog or a popover is open, or when the key was used', async () => {
  open('/calendar', office);
  await pressCard();
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  const used = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true });
  used.preventDefault();
  document.dispatchEvent(used);
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Filter' }));
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Filter' }));
  const dialog = document.createElement('dialog');
  document.body.append(dialog);
  dialog.showModal();
  fireEvent.keyDown(dialog, { key: 'Escape' });
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  dialog.remove();
});

it('asks before Escape loses what was typed, keeps it, and closes it when told', async () => {
  open('/calendar', office);
  await pressCard();
  await type('Time', '10:00');
  const time = screen.getByLabelText('Time');
  time.focus();
  fireEvent.keyDown(time, { key: 'Escape' });
  const stay = await screen.findByRole('button', { name: 'Keep typing' });
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  fireEvent.click(stay);
  expect(document.activeElement).toBe(time);
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '10:00');
  fireEvent.keyDown(time, { key: 'Escape' });
  await press('Close without saving');
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /^9:30 Slow Flow/ }));
  });
});

it('keeps the question when a second press or Escape would lose what was typed', async () => {
  const second = at('ses_2', '2027-01-05', '11:00');
  const third = at('ses_3', '2027-01-05', '12:00');
  open('/calendar', withOffice([tuesday, second, third]));
  await pressCard();
  await type('Time', '10:00');
  fireEvent.keyDown(screen.getByLabelText('Time'), { key: 'Escape' });
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(screen.getByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(within(panel()).getByText(/Tuesday, January 5/)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Keep typing' }));
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '10:00');
  fireEvent.click(screen.getByRole('button', { name: /^11 Slow Flow/ }));
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: /^12 Slow Flow/ }));
  expect(screen.getByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(within(panel()).getByText(/Tuesday, January 5/)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Close without saving' }));
  const shown = await screen.findByRole('complementary', { name: 'Slow Flow' });
  expect(within(shown).getByText(/12:00/)).toBeTruthy();
});

it('keeps the panel, what was typed and the focus on Day while the next read runs', async () => {
  open('/calendar?view=week&day=2027-01-04&session=ses_1', office);
  const before = await screen.findByRole('complementary', { name: 'Slow Flow' });
  await type('Time', '10:00');
  const dayButton = screen.getByRole('button', { name: 'Day' });
  dayButton.focus();
  fireEvent.click(dayButton);
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBe(before);
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '10:00');
  expect(screen.queryByRole('button', { name: 'Keep typing' })).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Day' }));
});

it('gives the focus back to the session only when Escape or its close button closed the panel', async () => {
  open('/calendar?view=week&day=2027-01-04&session=ses_1', office);
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  const today = screen.getByRole('button', { name: 'Today' });
  today.focus();
  fireEvent.click(today);
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Today' }));
  cleanup();
  open('/calendar?view=week&day=2027-01-04&session=ses_1', office);
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  fireEvent.keyDown(document, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('button', { name: /^9:30 Slow Flow/ }));
  });
});

it('asks too before something typed gives way to another session', async () => {
  const second = at('ses_2', '2027-01-06', '11:00');
  open('/calendar', withOffice([tuesday, second]));
  await pressCard();
  await type('Time', '10:00');
  fireEvent.click(screen.getByRole('button', { name: /^11 Slow Flow/ }));
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(within(panel()).getByText(/Tuesday, January 5/)).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Close without saving' }));
  expect(
    await within(await screen.findByRole('complementary')).findByText(/Wednesday, January 6/),
  ).toBeTruthy();
});

it('says it is saved, and the next save sends the new version', async () => {
  const edited = session('ses_1', {
    version: 2,
    when: { ...tuesday.when, time: '10:00' },
    plan: { ...plan, time: '10:00' },
  });
  const movedSent = open('/calendar', {
    ...office,
    '/api/v1/sessions/change': {},
    '/api/v1/schedule/office': [
      { items: [tuesday], time_zone: 'America/New_York' },
      { items: [edited], time_zone: 'America/New_York' },
    ],
  });
  await pressCard();
  await type('Time', '10:00');
  await press('Save');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '10:00');
  await type('Time', '11:00');
  await press('Save');
  await waitFor(() => {
    expect(movedSent).toHaveLength(2);
  });
  expect(movedSent[1]?.input).toMatchObject({
    session_id: 'ses_1',
    version: 2,
    plan: { time: '11:00' },
  });
});

it('shows a colleague’s change in a form in which nothing was typed', async () => {
  const changed = session('ses_1', { version: 2, plan: { ...plan, time: '11:00' } });
  const reads: string[] = [];
  open(
    '/calendar',
    {
      ...office,
      '/api/v1/me': owner,
      '/api/v1/desk/roster': roster([eve], true),
      '/api/v1/desk/check-in': {},
      '/api/v1/schedule/office': [
        { items: [tuesday], time_zone: 'America/New_York' },
        { items: [changed], time_zone: 'America/New_York' },
      ],
    },
    { onRead: (path) => reads.push(path) },
  );
  await pressCard();
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '09:30');
  await press('Check in: Eve Hill');
  await waitFor(() => {
    expect(reads.filter((one) => one.startsWith('/api/v1/schedule/office')).length).toBeGreaterThan(
      1,
    );
  });
  await waitFor(() => {
    expect(screen.getByLabelText('Time')).toHaveProperty('value', '11:00');
  });
});

it('keeps what was typed with its old version when a colleague changes it meanwhile', async () => {
  const changed = session('ses_1', { version: 2, plan: { ...plan, time: '11:00' } });
  const reads: string[] = [];
  const sent = open(
    '/calendar',
    {
      ...office,
      '/api/v1/me': owner,
      '/api/v1/desk/roster': roster([eve], true),
      '/api/v1/desk/check-in': {},
      '/api/v1/sessions/change': refused('changed_meanwhile'),
      '/api/v1/schedule/office': [
        { items: [tuesday], time_zone: 'America/New_York' },
        { items: [changed], time_zone: 'America/New_York' },
      ],
    },
    { onRead: (path) => reads.push(path) },
  );
  await pressCard();
  await type('Time', '10:00');
  await press('Check in: Eve Hill');
  await waitFor(() => {
    expect(reads.filter((one) => one.startsWith('/api/v1/schedule/office')).length).toBeGreaterThan(
      1,
    );
  });
  expect(screen.getByLabelText('Time')).toHaveProperty('value', '10:00');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/sessions/change');
  });
  expect(sent.at(-1)?.input).toMatchObject({ session_id: 'ses_1', version: 1 });
});

it('goes to a day outside what is shown, and keeps the session open', async () => {
  const moved = session('ses_1', {
    version: 2,
    when: {
      ...tuesday.when,
      day: '2027-01-07',
      starts_at: '2027-01-07T14:30:00Z',
      ends_at: '2027-01-07T15:30:00Z',
    },
  });
  open('/calendar?view=day&day=2027-01-05&session=ses_1', {
    ...office,
    '/api/v1/sessions/change': {},
    '/api/v1/schedule/office': [
      { items: [tuesday], time_zone: 'America/New_York' },
      { items: [moved], time_zone: 'America/New_York' },
    ],
  });
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  await type('Day', '2027-01-07');
  await press('Save');
  expect(await screen.findByRole('heading', { name: /Thu, Jan 7/ })).toBeTruthy();
  const shownPanel = await screen.findByRole('complementary', { name: 'Slow Flow' });
  expect(within(shownPanel).getByText(/Thursday, January 7/)).toBeTruthy();
  expect(await screen.findByText('Saved.')).toBeTruthy();
});

it('shows the roster, check-in and booking to the owner, and the edit fields too', async () => {
  open('/calendar', {
    ...office,
    '/api/v1/me': owner,
    '/api/v1/desk/roster': roster([eve], true),
  });
  await pressCard();
  expect(await screen.findByRole('heading', { level: 3, name: 'Who comes' })).toBeTruthy();
  expect(screen.getByRole('link', { name: 'Who comes' }).getAttribute('href')).toBe(
    '/today?studio=stu_1&day=2027-01-05&session=ses_1',
  );
  expect(await screen.findByText('Eve Hill')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Check in: Eve Hill' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Book someone' })).toBeTruthy();
  expect(screen.getByLabelText('Time')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Cancel this one' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Change it from a day on' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'End the series' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Change this one' })).toBeNull();
  const facts = within(panel()).getByText(/Open.*booked/);
  expect(facts.textContent).not.toContain('60 min');
  expect(facts.textContent).not.toContain('Bo Lee');
  expect(facts.textContent).not.toContain('Blue room');
});

it('shows who comes to the desk, without the fields to change the session', async () => {
  open('/calendar', {
    ...office,
    '/api/v1/me': desk,
    '/api/v1/desk/roster': roster([eve], true),
  });
  await pressCard();
  expect(await screen.findByText('Eve Hill')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Check in: Eve Hill' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Book someone' })).toBeTruthy();
  expect(screen.queryByLabelText('Time')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Cancel this one' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Change it from a day on' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'End the series' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Change this one' })).toBeNull();
});

it('shows who comes to an instructor for their own session, and reads nothing for another’s', async () => {
  open('/calendar', {
    ...office,
    '/api/v1/me': instructor('per_2'),
    '/api/v1/desk/roster': roster([eve], true),
  });
  await pressCard();
  expect(await screen.findByText('Eve Hill')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Check in: Eve Hill' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Book someone' })).toBeNull();
  expect(screen.queryByLabelText('Time')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Cancel this one' })).toBeNull();
  cleanup();
  const reads: string[] = [];
  open(
    '/calendar',
    { ...office, '/api/v1/me': instructor('per_9') },
    { onRead: (path) => reads.push(path) },
  );
  await pressCard();
  expect(await screen.findByRole('heading', { level: 2, name: 'Slow Flow' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Who comes' })).toBeNull();
  expect(screen.queryByRole('button', { name: /Check in/ })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Book someone' })).toBeNull();
  expect(screen.queryByLabelText('Time')).toBeNull();
  expect(screen.queryByRole('button', { name: 'Cancel this one' })).toBeNull();
  expect(reads.some((one) => one.startsWith('/api/v1/desk/roster'))).toBe(false);
  expect(screen.queryByRole('alert')).toBeNull();
});

it('checks someone in, and books someone', async () => {
  const sent = open('/calendar', {
    ...office,
    '/api/v1/me': owner,
    '/api/v1/desk/roster': roster([eve], true),
    '/api/v1/desk/check-in': {},
    '/api/v1/desk/find': { items: [eveHere] },
    '/api/v1/desk/book': { booking_id: 'bok_2', state: 'booked', kept_until: null },
  });
  await pressCard();
  await press('Check in: Eve Hill');
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({
      path: '/api/v1/desk/check-in',
      input: { studio_id: 'stu_1', booking_id: 'bok_1' },
    });
  });
  await press('Book someone');
  await type('Name, email or phone', 'Eve');
  await press(/^Book: Eve Hill, 9:30.*Slow Flow$/);
  await waitFor(() => {
    expect(sent.at(-1)).toMatchObject({
      path: '/api/v1/desk/book',
      input: { studio_id: 'stu_1', session_id: 'ses_1', person_id: 'per_5' },
    });
  });
});

it('keeps the change of a session that is over behind its button', async () => {
  const over = session('ses_1', {
    when: { ...tuesday.when, ends_at: '2027-01-05T13:00:00Z' },
  });
  open('/calendar', withOffice([over]));
  await pressCard();
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  expect(within(panel()).getByText(/60 min/)).toBeTruthy();
  expect(screen.queryByLabelText('Time')).toBeNull();
  await press('Change this one');
  expect(await screen.findByLabelText('Time')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Go back' })).toBeTruthy();
});

it('shows a private session under its kind, with who comes, and no booking', async () => {
  const priv = session('ses_1', { appointment_option_id: 'apo_1' });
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
  open('/calendar?session=ses_1', {
    ...office,
    '/api/v1/me': owner,
    '/api/v1/appointments/options/office': { items: [hour] },
    '/api/v1/desk/roster': roster([eve], true),
    '/api/v1/schedule/office': { items: [priv], time_zone: 'America/New_York' },
  });
  expect(await screen.findByRole('complementary', { name: 'Slow Flow, One hour' })).toBeTruthy();
  expect(await screen.findByText('Eve Hill')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Check in: Eve Hill' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Book someone' })).toBeNull();
});
