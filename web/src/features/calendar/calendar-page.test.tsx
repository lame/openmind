// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { office, plan, tuesday } from '../../testing/harbour-week.ts';
import { alertText, ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
const pressCard = async () => {
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
};

it('shows every day of the week, with who teaches and where', async () => {
  open('/calendar', office);
  const day = await screen.findByRole('region', { name: /Tuesday, January 5/ });
  expect(await within(day).findByText(/9:30\sAM Slow Flow/)).toBeTruthy();
  expect(await within(day).findByText('Bo Lee')).toBeTruthy();
  expect(within(day).getByText('Blue room')).toBeTruthy();
  // A list on a phone goes on until a week from today. Side by side there are only seven days.
  expect(screen.getAllByText('Nothing planned')).toHaveLength(7);
  const last = screen.getByRole('region', { name: /Monday, January 11/ });
  expect(last.dataset['only']).toBe('list');
  expect(
    screen.getByRole('region', { name: /Sunday, January 10/ }).dataset['only'],
  ).toBeUndefined();
});

it('begins a list with today, and shows the earlier days when asked', async () => {
  open('/calendar', office);
  const monday = await screen.findByRole('region', { name: /Monday, January 4/ });
  expect(monday.dataset['only']).toBe('week');
  await press('Earlier days of this week');
  expect(monday.dataset['only']).toBeUndefined();
  // It stays where it was, so that a keyboard does not lose its place.
  await press('Earlier days of this week');
  expect(monday.dataset['only']).toBe('week');
  cleanup();
  open('/calendar?day=2027-01-13', office);
  expect(await screen.findAllByText('Nothing planned')).toHaveLength(7);
  expect(screen.queryByRole('button', { name: 'Earlier days of this week' })).toBeNull();
});

it('says how full each class is, and which are one’s own', async () => {
  const items = [
    { ...tuesday, booked: 10, waiting: 2 },
    { ...tuesday, session_id: 'ses_2', plan: { ...plan, instructor_id: 'per_1' }, booked: 3 },
  ];
  open('/calendar', {
    ...office,
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  });
  const [full, own] = await screen.findAllByRole('button', { name: /Slow Flow/ });
  expect(full?.textContent).toMatch(/10 of 10 booked.*2 waiting/);
  expect(full?.textContent).not.toContain('Yours');
  expect(own?.textContent).toMatch(/Yours.*3 of 10 booked/);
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
  await press('Change this one');
  await type('Time', '10:00');
  await press('Save');
  await isClosed();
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
  await isClosed();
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
  await isClosed();
  await pressCard();
  await press('Cancel this one');
  await type('Reason, for staff', 'Holiday');
  await press('Cancel this one');
  await isClosed();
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
