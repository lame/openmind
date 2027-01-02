// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay, office, plan, tuesday } from '../../testing/harbour-week.ts';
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

const putDown = (bar: HTMLElement, key = 'ArrowDown'): void => {
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key });
  fireEvent.click(put);
};

const sendThroughQuestion = async (sentLength: () => number): Promise<void> => {
  const dialog = await screen.findByRole('dialog', { name: /Move Slow Flow/ });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sentLength()).toBeGreaterThanOrEqual(1);
  });
};

const lineOf = async (name = 'Undo'): Promise<HTMLElement> => {
  const button = await screen.findByRole('button', { name });
  const line = button.closest('[role="group"]');
  if (!(line instanceof HTMLElement)) {
    throw new Error('The line is around its buttons.');
  }
  return line;
};

const advance = async (milliseconds: number): Promise<void> => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(milliseconds);
  });
};

it('says what went through, that emails wait, and offers Undo and a close', async () => {
  const booked = session('ses_1', { booked: 7, waiting: 2 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': [{}, {}] }));
  const bar = await lift();
  putDown(bar);
  await sendThroughQuestion(() => sent.length);
  const line = await lineOf();
  expect(line.textContent).toMatch(/Slow Flow: Tue, Jan 5, 9:45/);
  expect(line.textContent).toContain('7 emails go out in a minute.');
  expect(screen.getByRole('button', { name: 'Close' })).toBeTruthy();
  const heard = screen.getByRole('status').textContent;
  expect(heard).toMatch(/Slow Flow: Tue, Jan 5, 9:45/);
  expect(heard).toContain('7 emails go out in a minute.');
  expect(heard).toContain('Undo');
  expect(line.getAttribute('aria-live')).toBeNull();
  expect(sent[0]).toMatchObject({ path: '/api/v1/sessions/change' });
});

it('says nothing of emails where clients are not told', async () => {
  const quiet = session('ses_1', { booked: 3, clients_are_told: false });
  const sent = open('/calendar', withOffice([quiet], { '/api/v1/sessions/change': [{}, {}] }));
  const bar = await lift();
  putDown(bar);
  await sendThroughQuestion(() => sent.length);
  const line = await lineOf();
  expect(line.textContent).toMatch(/Slow Flow: Tue, Jan 5, 9:45/);
  expect(line.textContent).not.toMatch(/email/i);
});

it('puts a class back with the next version and the old plan, with nobody emailed', async () => {
  const booked = session('ses_1', { booked: 7, waiting: 2 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': [{}, {}] }));
  const bar = await lift();
  putDown(bar);
  await sendThroughQuestion(() => sent.length);
  const line = await lineOf();
  fireEvent.click(within(line).getByRole('button', { name: 'Undo' }));
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/sessions/change',
    input: {
      studio_id: 'stu_1',
      session_id: 'ses_1',
      day: '2027-01-05',
      plan,
      version: 2,
    },
  });
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
  const putBack = await lineOf('Close');
  expect(putBack.textContent).toContain('Put back. Nobody gets an email.');
  expect(screen.getByRole('status').textContent).toBe('Put back. Nobody gets an email.');
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('sends emails at once within eleven minutes and says that undoing sends another', async () => {
  const booked = session('ses_1', { booked: 1 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': [{}, {}] }));
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowUp' });
  fireEvent.keyDown(put, { key: 'ArrowUp' });
  fireEvent.click(put);
  await sendThroughQuestion(() => sent.length);
  const line = await lineOf();
  expect(line.textContent).toContain('Emails were sent.');
  expect(line.textContent).toContain('Undoing sends another.');
  fireEvent.click(within(line).getByRole('button', { name: 'Undo' }));
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  const putBack = await lineOf('Close');
  expect(putBack.textContent).toContain('Put back. Another email goes out.');
});

it('knows that emails go at once when it began soon, also when it was moved far away', async () => {
  const soon = session('ses_1', {
    booked: 1,
    when: {
      day: '2027-01-05',
      time: '09:10',
      starts_at: '2027-01-05T14:10:00Z',
      ends_at: '2027-01-05T15:10:00Z',
    },
  });
  const sent = open('/calendar', withOffice([soon], { '/api/v1/sessions/change': {} }));
  putDown(await lift(/^9:10 Slow Flow/), 'ArrowRight');
  await sendThroughQuestion(() => sent.length);
  expect((await lineOf()).textContent).toContain('Emails were sent.');
});

it('says nothing of emails when somebody only waits', async () => {
  const waited = session('ses_1', { booked: 0, waiting: 2 });
  const sent = open('/calendar', withOffice([waited], { '/api/v1/sessions/change': {} }));
  putDown(await lift());
  await sendThroughQuestion(() => sent.length);
  expect((await lineOf()).textContent).not.toMatch(/email/i);
});

it('gives the focus to the session when the line is closed', async () => {
  open('/calendar', withOffice([session('ses_1')], { '/api/v1/sessions/change': {} }));
  putDown(await lift());
  const close = within(await lineOf()).getByRole('button', { name: 'Close' });
  close.focus();
  fireEvent.click(close);
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('puts a whole series back through the new series with the opposite shift', async () => {
  const series: Series = {
    ...everyWednesday,
    repeats: { days: ['wednesday', 'saturday'], every_weeks: 1, until: '2027-03-31' },
  };
  const sent = open(
    '/calendar',
    withOffice([wednesday()], {
      '/api/v1/series': { items: [series] },
      '/api/v1/series/reach': { sessions: 12, bookings: 30, waiting: 2 },
      '/api/v1/series/change': [{ series_id: 'ser_2', sessions: 12 }, {}],
    }),
  );
  const bar = await lift();
  putDown(bar, 'ArrowRight');
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  const whole = await within(dialog).findByRole('radio', {
    name: 'This one and all after it, 12 sessions, 30 bookings',
  });
  fireEvent.click(whole);
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  const line = await lineOf();
  expect(line.textContent).toMatch(/Slow Flow and all after it: Thu, Jan 7, 9:30/);
  expect(line.textContent).toContain('The emails go out in a minute.');
  fireEvent.click(within(line).getByRole('button', { name: 'Undo' }));
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/series/change',
    input: {
      studio_id: 'stu_1',
      series_id: 'ser_2',
      from: '2027-01-07',
      repeats: series.repeats,
      plan,
      shift_days: -1,
      version: 1,
    },
  });
  await waitFor(() => {
    expect(screen.getByRole('status').textContent).toBe('Put back. Nobody gets an email.');
  });
});

it('shows and says why the server refused the undo, and takes the line away', async () => {
  const booked = session('ses_1', { booked: 1 });
  open(
    '/calendar',
    withOffice([booked], {
      '/api/v1/sessions/change': [{}, refused('changed_meanwhile')],
    }),
  );
  const bar = await lift();
  putDown(bar);
  const dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  const line = await lineOf();
  fireEvent.click(within(line).getByRole('button', { name: 'Undo' }));
  const alert = await screen.findByRole('alert');
  const words = 'Someone else changed this meanwhile. Look at it again, then repeat it.';
  expect(alert.textContent).toContain(words);
  expect(screen.getByRole('status').textContent).toBe(words);
  expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
});

it('takes the line away after twelve seconds unless the focus is in it', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
  open('/calendar', withOffice([session('ses_1')], { '/api/v1/sessions/change': [{}, {}] }));
  let bar = await lift();
  putDown(bar);
  await waitFor(() => {
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });
  const undo = screen.getByRole('button', { name: 'Undo' });
  undo.focus();
  await advance(12_000);
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  const box = await card();
  box.focus();
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
  cleanup();
  open('/calendar', withOffice([session('ses_1')], { '/api/v1/sessions/change': [{}, {}] }));
  bar = await lift();
  putDown(bar);
  await waitFor(() => {
    expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  });
  await advance(12_000);
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
});

it('keeps a waiting line while it is held, says emails were sent at sixty seconds, and goes after', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
  const booked = session('ses_1', { booked: 1 });
  const sent = open('/calendar', withOffice([booked], { '/api/v1/sessions/change': [{}, {}] }));
  const bar = await lift();
  putDown(bar);
  await sendThroughQuestion(() => sent.length);
  const undo = await screen.findByRole('button', { name: 'Undo' });
  expect(undo).toBeTruthy();
  undo.focus();
  await advance(12_000);
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  await advance(48_000);
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  const line = await lineOf();
  expect(line.textContent).toContain('Emails were sent.');
  expect(line.textContent).toContain('Undoing sends another.');
  await advance(12_000);
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  const box = await card();
  box.focus();
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
});

it('replaces the line with the next change and keeps it while lifting', async () => {
  const booked = session('ses_1', { booked: 1 });
  open('/calendar', withOffice([booked], { '/api/v1/sessions/change': [{}, {}, {}] }));
  let bar = await lift();
  putDown(bar);
  let dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  const line = await lineOf();
  expect(line.textContent).toMatch(/9:45/);
  bar = await lift();
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  putDown(bar, 'ArrowUp');
  dialog = await screen.findByRole('dialog', { name: 'Move Slow Flow?' });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    const next = screen.getByRole('button', { name: 'Undo' }).closest('[role="group"]');
    expect(next?.textContent).toMatch(/9:15/);
  });
  expect(screen.getAllByRole('button', { name: 'Undo' })).toHaveLength(1);
});

it('keeps the line while the pointer is over it', async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
  open('/calendar', withOffice([session('ses_1')], { '/api/v1/sessions/change': [{}] }));
  const bar = await lift();
  putDown(bar);
  const line = await lineOf();
  fireEvent.pointerEnter(line);
  await advance(12_000);
  expect(screen.getByRole('button', { name: 'Undo' })).toBeTruthy();
  fireEvent.pointerLeave(line);
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
});

it('takes the line away when another studio is chosen', async () => {
  const other = {
    ...bay,
    studio: { ...bay.studio, studio_id: 'stu_2', slug: 'annex', name: 'Annex' },
  };
  open('/calendar', {
    ...withOffice([session('ses_1')], { '/api/v1/sessions/change': [{}] }),
    '/api/v1/places': { items: [bay, other] },
  });
  const bar = await lift();
  putDown(bar);
  await screen.findByRole('button', { name: 'Undo' });
  fireEvent.change(screen.getByLabelText('Studio'), { target: { value: 'stu_2' } });
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
});
