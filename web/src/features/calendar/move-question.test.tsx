// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager, office, plan, tuesday } from '../../testing/harbour-week.ts';
import { open, refused } from '../../testing/screen.tsx';

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  cleanup();
});

type Session = Schemas['OfficeSession'];
type Series = Schemas['SeriesInfo'];

const session = (session_id: string, changes: Partial<Session> = {}): Session => ({
  ...tuesday,
  session_id,
  series_id: null,
  booked: 0,
  waiting: 0,
  ...changes,
});

const wednesday = (changes: Partial<Session> = {}): Session =>
  session('ses_1', {
    series_id: 'ser_1',
    when: {
      day: '2027-01-06',
      time: '09:30',
      starts_at: '2027-01-06T14:30:00Z',
      ends_at: '2027-01-06T15:30:00Z',
    },
    ...changes,
  });

const everyWednesday: Series = {
  series_id: 'ser_1',
  service_id: 'svc_1',
  from: '2027-01-06',
  repeats: { days: ['wednesday'], every_weeks: 1, until: null },
  plan,
  version: 4,
};

const withOffice = (items: readonly Session[], extra: object = {}) => ({
  ...office,
  '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  ...extra,
});

const card = async (name = /^9:30 Slow Flow/): Promise<HTMLElement> =>
  screen.findByRole('button', { name });

const lift = async (name = /^9:30 Slow Flow/): Promise<HTMLElement> => {
  const box = await card(name);
  box.focus();
  fireEvent.keyDown(box, { key: ' ' });
  return screen.findByRole('group', { name: /Move Slow Flow/ });
};

const putButton = (bar: HTMLElement): HTMLElement =>
  within(bar).getByRole('button', { name: 'Put it here' });

const putDown = (bar: HTMLElement, key = 'ArrowDown'): void => {
  const put = putButton(bar);
  fireEvent.keyDown(put, { key });
  fireEvent.click(put);
};

it('sends at once a class with nobody booked and in no series', async () => {
  const sent = open('/calendar', withOffice([session('ses_1')], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  putDown(bar);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('asks before moving, shows old and new and the people, and leaves it with Leave it', async () => {
  const booked = session('ses_1', { booked: 7, waiting: 2 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  expect(
    within(dialog).getByText(
      '7 people booked, 2 waiting. Who is booked keeps the place and gets an email.',
    ),
  ).toBeTruthy();
  const old = dialog.querySelector('del');
  const fresh = dialog.querySelector('ins');
  expect(old?.textContent).toContain('Before: ');
  expect(old?.textContent).toContain('Tue, Jan 5');
  expect(old?.textContent).toContain('9:30');
  expect(old?.textContent).toContain('10:30');
  expect(old?.textContent).toContain('AM');
  expect(fresh?.textContent).toContain('Now: ');
  expect(fresh?.textContent).toContain('9:45');
  expect(fresh?.textContent).toContain('10:45');
  const leave = within(dialog).getByRole('button', { name: 'Leave it' });
  expect(document.activeElement).toBe(leave);
  expect(sent).toHaveLength(0);
  fireEvent.click(leave);
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(sent).toHaveLength(0);
  expect(screen.queryByRole('button', { name: /^9:45 Slow Flow/ })).toBeNull();
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('leaves it by Escape without sending', async () => {
  const booked = session('ses_1', { booked: 1 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  // So a browser tells a dialog of Escape.
  fireEvent(dialog, new Event('cancel', { cancelable: true }));
  await waitFor(() => {
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  expect(sent).toHaveLength(0);
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('says nothing of an email where clients are not told', async () => {
  const booked = session('ses_1', { booked: 1, clients_are_told: false });
  open('/calendar', withOffice([booked], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  expect(within(dialog).getByText('1 person booked. Who is booked keeps the place.')).toBeTruthy();
  expect(dialog.textContent).not.toMatch(/email/i);
});

it('shows only this one and moves it with sessions/change', async () => {
  const sent = open(
    '/calendar',
    withOffice([wednesday()], {
      '/api/v1/series': { items: [everyWednesday] },
      '/api/v1/sessions/change': {},
    }),
  );
  const bar = await lift();
  putDown(bar, 'ArrowRight');
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  const onlyOne = await within(dialog).findByRole('radio', { name: 'Only this one' });
  expect(onlyOne instanceof HTMLInputElement && onlyOne.checked).toBe(true);
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/sessions/change',
    input: {
      studio_id: 'stu_1',
      session_id: 'ses_1',
      day: '2027-01-07',
      plan: { ...plan, time: '09:30', minutes: 60, instructor_id: 'per_2', room_id: 'rom_1' },
      version: 1,
    },
  });
});

it('moves the whole series with the days of reach, its days and its last day', async () => {
  const series: Series = {
    ...everyWednesday,
    repeats: { days: ['wednesday', 'saturday'], every_weeks: 1, until: '2027-03-31' },
  };
  const sent = open(
    '/calendar',
    withOffice([wednesday()], {
      '/api/v1/series': { items: [series] },
      '/api/v1/series/reach': { sessions: 12, bookings: 30, waiting: 2 },
      '/api/v1/series/change': { series_id: 'ser_2', sessions: 12 },
    }),
  );
  const bar = await lift();
  putDown(bar, 'ArrowRight');
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  const whole = await within(dialog).findByRole('radio', {
    name: 'This one and all after it, 12 sessions, 30 bookings',
  });
  expect(whole.hasAttribute('disabled')).toBe(false);
  fireEvent.click(whole);
  expect(
    within(dialog).getByText('Wednesday and Saturday become Thursday and Sunday.'),
  ).toBeTruthy();
  expect(
    within(dialog).getByText(
      '30 bookings, 2 waiting. Who is booked keeps the place and gets an email.',
    ),
  ).toBeTruthy();
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/series/change',
    input: {
      studio_id: 'stu_1',
      series_id: 'ser_1',
      from: '2027-01-06',
      repeats: { days: ['thursday', 'sunday'], every_weeks: 1, until: '2027-04-01' },
      plan,
      shift_days: 1,
      version: 4,
    },
  });
});

it('disables the whole series today, when changed alone, and farther than six days', async () => {
  open('/calendar', withOffice([session('ses_1', { series_id: 'ser_1' })]));
  let bar = await lift();
  putDown(bar);
  let dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  let whole = await within(dialog).findByRole('radio', {
    name: 'This one and all after it (from tomorrow on)',
  });
  expect(whole.hasAttribute('disabled')).toBe(true);
  expect(within(dialog).queryByText(/booked keeps the place/)).toBeNull();
  cleanup();
  open('/calendar', withOffice([session('ses_1', { series_id: 'ser_1', changed: true })]));
  bar = await lift();
  putDown(bar);
  dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  whole = await within(dialog).findByRole('radio', {
    name: 'This one and all after it (this one was changed by itself)',
  });
  expect(whole.hasAttribute('disabled')).toBe(true);
  cleanup();
  open('/calendar?view=month&day=2027-01-05', withOffice([wednesday()]));
  bar = await lift(/Slow Flow/);
  putDown(bar);
  dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  whole = await within(dialog).findByRole('radio', {
    name: 'This one and all after it (at most six days)',
  });
  expect(whole.hasAttribute('disabled')).toBe(true);
});

it('says when a private session is outside the hours of its new teacher, and Undo moves it back', async () => {
  const booker: Schemas['Me'] = {
    ...manager,
    permissions: [...manager.permissions, { permission: 'bookings.edit' }],
  };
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
  const priv = wednesday({
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  });
  const sent = open('/calendar', {
    ...withOffice([priv], { '/api/v1/appointments/move-for-client': [{}, {}] }),
    '/api/v1/me': booker,
    '/api/v1/appointments/options/office': { items: [hour] },
    '/api/v1/appointments/hours': {
      hours: [
        {
          on: { type: 'every', weekday: 'wednesday' },
          from: '09:00',
          until: '10:00',
          open: true,
        },
      ],
    },
  });
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow, One hour?' });
  expect(await within(dialog).findByText("This is outside of Bo's hours.")).toBeTruthy();
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  const line = (await screen.findByRole('button', { name: 'Undo' })).closest('[role="group"]');
  expect(line?.textContent).toContain('1 email goes out in a minute.');
  const undo = await screen.findByRole('button', { name: 'Undo' });
  fireEvent.click(undo);
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/appointments/move-for-client',
    input: {
      studio_id: 'stu_1',
      booking_id: 'bok_1',
      starts_at: '2027-01-06T14:30:00Z',
      instructor_id: 'per_2',
    },
  });
});

it('shows and says why the server refused the move', async () => {
  const booked = session('ses_1', { booked: 1 });
  open(
    '/calendar',
    withOffice([booked], { '/api/v1/sessions/change': refused('changed_meanwhile') }),
  );
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  const alert = await screen.findByRole('alert');
  const words = 'Someone else changed this meanwhile. Look at it again, then repeat it.';
  expect(alert.textContent).toContain(words);
  expect(screen.getByRole('status').textContent).toBe(words);
});
