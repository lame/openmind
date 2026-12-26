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
  expect(screen.getAllByText('Nothing planned')).toHaveLength(6);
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
