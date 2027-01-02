// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { bay, office, plan, tuesday } from '../../testing/harbour-week.ts';
import { alertText, ana, NEVER, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
});

const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
const pressCard = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
};

const session = (session_id: string, changes: Partial<typeof tuesday> = {}) => ({
  ...tuesday,
  session_id,
  ...changes,
});

const withOffice = (items: readonly (typeof tuesday)[]) => ({
  ...office,
  '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
});

const onSmallScreen = () => {
  const real = window.matchMedia.bind(window);
  vi.spyOn(window, 'matchMedia').mockImplementation((query) => {
    const list = real(query);
    if (query === '(max-width: 47.99rem)') {
      vi.spyOn(list, 'matches', 'get').mockReturnValue(true);
    }
    return list;
  });
};

it('shows the week in columns of days, with each session in its own', async () => {
  open('/calendar', office);
  const tuesdayColumn = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(await within(tuesdayColumn).findByRole('button', { name: /Slow Flow/ })).toBeTruthy();
  expect(within(tuesdayColumn).getByText('9:30 Slow Flow')).toBeTruthy();
  expect(screen.getByRole('group', { name: 'Monday, January 4' })).toBeTruthy();
  expect(screen.getByRole('group', { name: 'Sunday, January 10' })).toBeTruthy();
});

it('opens the day of a week head, and shows it together', async () => {
  open('/calendar', office);
  fireEvent.click(await screen.findByRole('button', { name: 'Tue 5, Tuesday, January 5' }));
  expect(await screen.findByRole('group', { name: 'Tuesday, January 5' })).toBeTruthy();
  fireEvent.change(screen.getByLabelText('Columns'), { target: { value: 'one' } });
  const together = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(within(together).getByRole('button', { name: /Slow Flow/ })).toBeTruthy();
});

it('gives a class without a teacher its own column, and groups by room', async () => {
  const loose = session('ses_2', { plan: { ...plan, instructor_id: null, room_id: null } });
  open('/calendar?view=day&day=2027-01-05', {
    ...withOffice([tuesday, loose]),
    '/api/v1/instructors/staff': {
      items: [{ person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false }],
    },
  });
  expect(await screen.findByRole('group', { name: 'Bo Lee' })).toBeTruthy();
  const none = await screen.findByRole('group', { name: 'No teacher yet' });
  expect(within(none).getByRole('button', { name: /Slow Flow/ })).toBeTruthy();
  fireEvent.change(screen.getByLabelText('Columns'), { target: { value: 'room' } });
  expect(await screen.findByRole('group', { name: 'Blue room' })).toBeTruthy();
  const noRoom = await screen.findByRole('group', { name: 'No room' });
  expect(within(noRoom).getByRole('button', { name: /Slow Flow/ })).toBeTruthy();
});

it('shows a month with its days and then opens the day when its number is pressed', async () => {
  open('/calendar?view=month&day=2027-01-05', office);
  expect(await screen.findByRole('heading', { name: 'January 2027' })).toBeTruthy();
  const fifth = await screen.findByRole('button', { name: /Tuesday, January 5, 1 session/ });
  expect(within(fifth.closest('div') ?? document.body).getByText('5')).toBeTruthy();
  expect(screen.getByRole('button', { name: /Slow Flow/ })).toBeTruthy();
  fireEvent.click(fifth);
  expect(await screen.findByRole('group', { name: 'Tuesday, January 5' })).toBeTruthy();
});

it('shows seven days as a list, with today named and an empty day said', async () => {
  open('/calendar?view=list&day=2027-01-05', office);
  const today = await screen.findByRole('region', { name: 'Today, Tuesday, January 5' });
  expect(within(today).getByRole('heading', { name: 'Today, Tuesday, January 5' })).toBeTruthy();
  expect(within(today).getByText('Bo Lee')).toBeTruthy();
  expect(within(today).getByText('Blue room')).toBeTruthy();
  const wednesday = screen.getByRole('region', { name: 'Wednesday, January 6' });
  expect(within(wednesday).getByText('Nothing planned')).toBeTruthy();
  expect(screen.getAllByRole('region')).toHaveLength(7);
});

it('narrows the week to the chosen teachers and the chosen room, and says how many', async () => {
  const staff = [
    { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false },
    { person_id: 'per_3', given_name: 'Ana', family_name: 'Ruiz', published: false },
  ];
  const red = {
    ...session('ses_2', { plan: { ...plan, instructor_id: 'per_3', room_id: 'rom_2' } }),
  };
  open('/calendar?view=day&day=2027-01-05', {
    ...withOffice([tuesday, red]),
    '/api/v1/instructors/staff': { items: staff },
    '/api/v1/places': {
      items: [
        {
          ...bay,
          rooms: [
            ...bay.rooms,
            { room_id: 'rom_2', location_id: 'loc_1', name: 'Red room', capacity: 8, version: 1 },
          ],
        },
      ],
    },
  });
  await press('Filter');
  fireEvent.click(await screen.findByRole('button', { name: 'Bo Lee' }));
  await screen.findByRole('button', { name: 'Filter (1)' });
  expect(screen.queryByRole('group', { name: 'Ana Ruiz' })).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Ana Ruiz' }));
  await screen.findByRole('button', { name: 'Filter (2)' });
  expect(screen.getByRole('group', { name: 'Ana Ruiz' })).toBeTruthy();
  fireEvent.change(screen.getByLabelText('Room shown'), { target: { value: 'rom_2' } });
  await screen.findByRole('button', { name: 'Filter (3)' });
  expect(screen.getByRole('group', { name: 'Ana Ruiz' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Bo Lee' }));
  await screen.findByRole('button', { name: 'Filter (2)' });
  expect(screen.queryByRole('group', { name: 'Bo Lee' })).toBeNull();
  expect(screen.getByRole('group', { name: 'Ana Ruiz' })).toBeTruthy();
});

it('steps by the days of the view it is in', async () => {
  open('/calendar', office);
  expect(await screen.findByRole('heading', { name: /Jan 4.*10/ })).toBeTruthy();
  await press('Earlier week');
  expect(await screen.findByRole('heading', { name: /Dec 28, 2026.*Jan 3, 2027/ })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Day' }));
  expect(await screen.findByRole('heading', { name: 'Tue, Dec 29' })).toBeTruthy();
  await press('Day before');
  expect(await screen.findByRole('heading', { name: 'Mon, Dec 28' })).toBeTruthy();
  await press('Today');
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Month' }));
  expect(await screen.findByRole('heading', { name: 'January 2027' })).toBeTruthy();
  await press('Earlier month');
  expect(await screen.findByRole('heading', { name: 'December 2026' })).toBeTruthy();
  await press('Today');
  expect(await screen.findByRole('heading', { name: 'January 2027' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'List' }));
  expect(await screen.findByRole('heading', { name: /From Tue, Jan 5/ })).toBeTruthy();
  await press('Later days');
  expect(await screen.findByRole('heading', { name: /From Tue, Jan 12/ })).toBeTruthy();
});

it('begins a narrow screen with one day, has three for the week, and dots for the month', async () => {
  onSmallScreen();
  const second = session('ses_2', {
    plan: { ...plan, time: '11:00' },
    when: { ...tuesday.when, time: '11:00' },
  });
  open('/calendar', withOffice([tuesday, second]));
  expect(await screen.findByRole('group', { name: 'Tuesday, January 5' })).toBeTruthy();
  expect(screen.queryByRole('group', { name: 'Wednesday, January 6' })).toBeNull();
  const view = screen.getByLabelText('View');
  fireEvent.change(view, { target: { value: 'week' } });
  expect(await screen.findByRole('group', { name: 'Wednesday, January 6' })).toBeTruthy();
  expect(await screen.findByRole('group', { name: 'Thursday, January 7' })).toBeTruthy();
  expect(screen.queryByRole('group', { name: 'Friday, January 8' })).toBeNull();
  fireEvent.change(view, { target: { value: 'month' } });
  const cell = await screen.findByRole('button', { name: /Tuesday, January 5, 2 sessions/ });
  const dots = cell.querySelector('[aria-hidden="true"]');
  expect(dots?.children).toHaveLength(2);
});

it('says how full each class is, how many are waiting, and the few places left', async () => {
  const full = session('ses_1', { booked: 10, waiting: 2 });
  const few = session('ses_2', { booked: 9 });
  const kept = session('ses_3', { booked: 10, kept: 2 });
  open('/calendar', withOffice([full, few, kept]));
  const fullBox = await screen.findByRole('button', { name: /10 of 10 booked.*2 waiting/ });
  expect(fullBox.textContent).toMatch(/10\/10/);
  expect(fullBox.textContent).toMatch(/2 waiting/);
  const fewBox = screen.getByRole('button', { name: /9 of 10 booked/ });
  expect(fewBox.textContent).toMatch(/1 left/);
  const keptBox = screen.getByRole('button', { name: /8 of 10 booked/ });
  expect(keptBox.textContent).toMatch(/8\/10/);
});

it('shows a draft, a private session, a called off one and one that is over', async () => {
  const draft = session('ses_1', { state: 'draft', series_id: null, waiting: 1 });
  open('/calendar', withOffice([draft]));
  const draftBox = await screen.findByRole('button', { name: /Draft/ });
  expect(draftBox.textContent).toContain('Draft');
  expect(draftBox.textContent).not.toContain('waiting');
  cleanup();
  const privateSession = session('ses_1', { appointment_option_id: 'apo_1', waiting: 2 });
  open('/calendar', withOffice([privateSession]));
  const privateBox = await screen.findByRole('button', { name: /Private/ });
  expect(privateBox.textContent).toContain('Private');
  expect(privateBox.textContent).not.toContain('waiting');
  expect(privateBox.textContent).not.toMatch(/\d+\/\d+/);
  cleanup();
  const cancelled = session('ses_1', { state: 'cancelled' });
  open('/calendar', withOffice([cancelled]));
  expect((await screen.findByRole('button', { name: /Cancelled/ })).textContent).toContain(
    'Cancelled',
  );
  cleanup();
  const over = session('ses_1', { when: { ...tuesday.when, ends_at: '2027-01-05T13:00:00Z' } });
  open('/calendar', withOffice([over]));
  expect(await screen.findByRole('button', { name: /Over/ })).toBeTruthy();
});

it('shows the client of a private session, and says both the client and that it is private', async () => {
  const privateSession = session('ses_1', {
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  });
  open('/calendar', withOffice([privateSession]));
  const box = await screen.findByRole('button', { name: /Private, Eve Hill/ });
  expect(box.textContent).toContain('Eve Hill');
  expect(box.textContent).not.toContain('Private');
});

it('shows Private when a private session has no named client, and no client on a class', async () => {
  const unnamed = session('ses_1', {
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: '', family_name: '' },
  });
  open('/calendar', withOffice([unnamed]));
  const box = await screen.findByRole('button', { name: /Private/ });
  expect(box.textContent).toContain('Private');
  cleanup();
  const noClient = session('ses_1', { appointment_option_id: 'apo_1' });
  open('/calendar', withOffice([noClient]));
  const plain = await screen.findByRole('button', { name: /Private/ });
  expect(plain.textContent).toContain('Private');
  cleanup();
  const classWithClient = session('ses_1', {
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  });
  open('/calendar', withOffice([classWithClient]));
  const classBox = await screen.findByRole('button', { name: /0\/10/ });
  expect(classBox.textContent).not.toContain('Eve Hill');
  expect(classBox.getAttribute('aria-label')).not.toContain('Eve Hill');
});

it('says which class is the reader’s own', async () => {
  const own = session('ses_1', { plan: { ...plan, instructor_id: 'per_1' } });
  open('/calendar', {
    ...withOffice([own]),
    '/api/v1/instructors/staff': {
      items: [{ person_id: 'per_1', given_name: 'Ana', family_name: 'Diaz', published: false }],
    },
  });
  const box = await screen.findByRole('button', { name: /Slow Flow.*Yours/ });
  expect(box.textContent).toContain('Ana');
});

it('leads with the arrows from one stop to the next, and only one is a stop for Tab', async () => {
  const first = session('ses_1');
  const second = session('ses_2', {
    when: {
      ...tuesday.when,
      day: '2027-01-06',
      time: '11:00',
      starts_at: '2027-01-06T16:00:00Z',
      ends_at: '2027-01-06T17:00:00Z',
    },
    plan: { ...plan, time: '11:00' },
  });
  open('/calendar', withOffice([first, second]));
  const one = await screen.findByRole('button', { name: /^9:30 Slow Flow/ });
  const two = screen.getByRole('button', { name: /^11 Slow Flow/ });
  const stops = [...document.querySelectorAll<HTMLElement>('[data-stop]')];
  expect(stops.filter((oneStop) => oneStop.tabIndex === 0)).toHaveLength(1);
  one.focus();
  fireEvent.keyDown(one, { key: 'ArrowRight' });
  expect(document.activeElement).toBe(two);
});

it('uses the clock of the studio for now, not the clock of the device', async () => {
  open('/calendar', office, { timeZone: 'UTC' });
  const scroller = await screen.findByRole('group', { name: 'Calendar' });
  await waitFor(() => {
    expect(scroller.scrollTop).toBe(46);
  });
  const dot = document.querySelector<HTMLElement>('[class*="nowDot"]');
  expect(dot?.style.top).toBe('92px');
});

it('says first what one sees, and then the whole day and the time', async () => {
  open('/calendar', office);
  expect(
    await screen.findByRole('button', {
      name: /^9:30 Slow Flow, Bo · 0\/10, Tuesday, January 5, .*0 of 10 booked$/,
    }),
  ).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Tue 5, Tuesday, January 5' })).toBeTruthy();
});

it('keeps the open session when the view or a filter changes, and takes its day', async () => {
  open('/calendar?view=week&day=2027-01-04&session=ses_1', office);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Filter' })).toBeTruthy();
  fireEvent.click(screen.getByRole('button', { name: 'Day' }));
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
});

it('still scrolls once for a set of days after its sessions are there', async () => {
  let answer: (response: Response) => void = () => undefined;
  const waiting = new Promise<Response>((resolve) => {
    answer = resolve;
  });
  open('/calendar', { ...office, '/api/v1/schedule/office': waiting });
  const scroller = await screen.findByRole('group', { name: 'Calendar' });
  expect(scroller.scrollTop).toBe(0);
  answer(
    Response.json({
      items: [tuesday],
      time_zone: 'America/New_York',
    }),
  );
  await waitFor(() => {
    expect(scroller.scrollTop).toBe(46);
  });
});

it('shows the frame, heads and hours while the first read runs, and for a month too', async () => {
  open('/calendar', { ...office, '/api/v1/schedule/office': NEVER });
  await waitFor(() => {
    expect(document.querySelector('[aria-busy="true"]')).toBeTruthy();
  });
  expect(screen.getByRole('button', { name: 'Tue 5, Tuesday, January 5' })).toBeTruthy();
  expect(screen.getByText('7 AM')).toBeTruthy();
  cleanup();
  open('/calendar?view=month', { ...office, '/api/v1/schedule/office': NEVER });
  expect(
    await screen.findByRole('button', { name: 'Tuesday, January 5, 0 sessions' }),
  ).toBeTruthy();
});

it('shows the grid busy and says it is reading until the answer is there', async () => {
  open('/calendar', { ...office, '/api/v1/schedule/office': NEVER });
  await waitFor(() => {
    expect(document.querySelector('[aria-busy="true"]')).toBeTruthy();
  });
  expect(screen.getAllByText('One moment…').length).toBeGreaterThan(0);
});

it('speaks Spanish across the week', async () => {
  open('/calendar', office, { language: 'es' });
  expect(await screen.findByRole('heading', { name: /4.*10 ene/ })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Día' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Semana' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Planear una clase' })).toBeTruthy();
  expect(await screen.findByRole('group', { name: /martes, 5 de enero/i })).toBeTruthy();
});

it('leads to who comes, for the desk and for who gives the class', async () => {
  const me = (permission: string, person_id = 'per_1') => ({
    ...ana,
    person_id,
    permissions: [{ permission: 'schedule.view' }, { permission }],
  });
  open('/calendar', { ...office, '/api/v1/me': me('bookings.edit') });
  await pressCard();
  const link = await screen.findByRole('link', { name: 'Who comes' });
  expect(link.getAttribute('href')).toBe('/today?studio=stu_1&day=2027-01-05&session=ses_1');
  cleanup();
  open('/calendar', { ...office, '/api/v1/me': me('hours.own', 'per_2') });
  await pressCard();
  expect(await screen.findByRole('link', { name: 'Who comes' })).toBeTruthy();
  cleanup();
  open('/calendar', { ...office, '/api/v1/me': me('hours.own') });
  await pressCard();
  expect(await screen.findByRole('button', { name: 'Close' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Who comes' })).toBeNull();
});

it('plans a weekly class, and says when the room is taken', async () => {
  const taken = refused('room_taken', [], { day: '2027-01-12' });
  const sent = open('/calendar', { ...office, '/api/v1/series/create': [taken, {}] });
  await press('Plan a class');
  fireEvent.click(await screen.findByLabelText('Thursday'));
  await type('Time', '18:00');
  await type('Room', 'rom_1');
  await press('Save');
  expect(await alertText()).toContain('January 12');
  await press('Save');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({
    studio_id: 'stu_1',
    service_id: 'svc_1',
    from: '2027-01-05',
    repeats: { days: ['tuesday', 'thursday'], every_weeks: 1 },
    plan: { time: '18:00', minutes: 60, capacity: 10, online_capacity: 0, room_id: 'rom_1' },
  });
});

it('plans a single time that only staff see', async () => {
  const sent = open('/calendar', { ...office, '/api/v1/sessions/create': {} });
  await press('Plan a class');
  await type('How often', 'once');
  await type('Day', '2027-01-09');
  fireEvent.click(await screen.findByLabelText('Only staff see it for now'));
  await press('Save');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({ day: '2027-01-09', draft: true });
});

it('changes one time, and leaves its series', async () => {
  const sent = open('/calendar', { ...office, '/api/v1/sessions/change': {} });
  await pressCard();
  await type('Time', '10:00');
  await press('Save');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(sent.at(-1)).toMatchObject({
    path: '/api/v1/sessions/change',
    input: { session_id: 'ses_1', day: '2027-01-05', version: 1, plan: { ...plan, time: '10:00' } },
  });
});

it('changes a series from tomorrow on', async () => {
  const sent = open('/calendar', { ...office, '/api/v1/series/change': {} });
  await pressCard();
  await press('Change it from a day on');
  await type('Minutes', '75');
  await press('Save');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(sent.at(-1)?.input).toMatchObject({
    series_id: 'ser_1',
    from: '2027-01-06',
    version: 4,
    repeats: { days: ['tuesday'] },
    plan: { minutes: 75 },
  });
});

it('ends a series, and cancels one time', async () => {
  const answers = { '/api/v1/series/end': {}, '/api/v1/sessions/cancel': {} };
  const sent = open('/calendar', { ...office, ...answers });
  await pressCard();
  await press('End the series');
  await press('End the series');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  await press('Cancel this one');
  await type('Reason, for staff', 'Holiday');
  await press('Cancel this one');
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(screen.getByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(sent.map(({ input }) => input)).toMatchObject([
    { series_id: 'ser_1', last_day: '2027-01-05' },
    { session_id: 'ses_1', reason: 'Holiday' },
  ]);
});

it('says who hears of it before a time is cancelled', async () => {
  const withThese = (facts: object) => ({
    ...office,
    '/api/v1/schedule/office': { items: [{ ...tuesday, ...facts }], time_zone: 'x' },
  });
  open('/calendar', withThese({ booked: 3, waiting: 1 }));
  await pressCard();
  await press('Cancel this one');
  const form = (await screen.findByLabelText('Reason, for staff')).closest('form');
  expect(form?.textContent).toMatch(
    /3 people have a place. One person is waiting for a place. They get an email that it is cancelled.*who has no email.*back on their pass/,
  );
  expect(form?.textContent).toContain('It is not in the email.');
  expect(form?.textContent).toContain('Whoever teaches it gets no email about this');
  cleanup();
  open('/calendar', withThese({ waiting: 1, clients_are_told: false }));
  await pressCard();
  await press('Cancel this one');
  expect(
    await screen.findByText(
      'One person is waiting for a place. No email about it goes to clients, so please tell them yourself.',
    ),
  ).toBeTruthy();
  cleanup();
  // Who gives a private session hears of it.
  open('/calendar', withThese({ appointment_option_id: 'apo_1' }));
  await pressCard();
  await press('Cancel this one');
  expect(await screen.findByText(/Nobody has a place, so no client has to be told/)).toBeTruthy();
  expect(screen.queryByText(/Whoever teaches it/)).toBeNull();
});

it('shows a draft to everyone', async () => {
  const items = [{ ...tuesday, state: 'draft', series_id: null }];
  const sent = open('/calendar', {
    ...office,
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
    '/api/v1/sessions/open': {},
  });
  await pressCard();
  await press('Show it to everyone');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ studio_id: 'stu_1', session_id: 'ses_1' });
  });
});

it('shows no way to change anything to who may only look', async () => {
  const me = { ...ana, permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }] };
  open('/calendar', { ...office, '/api/v1/me': me });
  await pressCard();
  expect(await screen.findByRole('button', { name: 'Close' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Plan a class' })).toBeNull();
  expect(screen.queryByRole('button', { name: 'Change this one' })).toBeNull();
  expect(screen.queryByRole('link', { name: 'Settings' })).toBeNull();
});

it('opens a month with the day of the address, and goes on to the day by its number', async () => {
  const sent = open('/calendar?view=month&day=2027-01-20', office);
  expect(await screen.findByRole('heading', { name: 'January 2027' })).toBeTruthy();
  const fifth = await screen.findByRole('button', { name: /Tuesday, January 5, 1 session/ });
  fireEvent.click(fifth);
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  expect(sent).toEqual([]);
});
