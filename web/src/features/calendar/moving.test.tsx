// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { momentOn } from '../../domain/days.ts';
import { manager, office, plan, tuesday } from '../../testing/harbour-week.ts';
import { open, press, refused, type } from '../../testing/screen.tsx';

const boxFactsDraws = vi.hoisted(() => ({ count: 0 }));

vi.mock('./box-facts.tsx', async (importOriginal) => {
  const actual = await importOriginal<typeof import('./box-facts.tsx')>();
  return {
    ...actual,
    useBoxFacts: (studio: Parameters<typeof actual.useBoxFacts>[0]) => {
      boxFactsDraws.count += 1;
      return actual.useBoxFacts(studio);
    },
  };
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  cleanup();
});

type Session = Schemas['OfficeSession'];

const session = (session_id: string, changes: Partial<Session> = {}): Session => ({
  ...tuesday,
  session_id,
  series_id: null,
  ...changes,
});

const plain: Session = { ...tuesday, series_id: null };

const withOffice = (items: readonly Session[], extra: object = {}) => ({
  ...office,
  '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
  ...extra,
});

const card = async () => screen.findByRole('button', { name: /^9:30 Slow Flow/ });

const lift = async () => {
  const box = await card();
  box.focus();
  fireEvent.keyDown(box, { key: ' ' });
  return screen.findByRole('group', { name: /Move Slow Flow/ });
};

const heard = (): string => screen.getByRole('status').textContent;

const rect = (left: number, top: number, width: number, height: number): DOMRect =>
  new DOMRect(left, top, width, height);

function mockGeometry(stop: Element): void {
  const columns = [...document.querySelectorAll('[data-column]')];
  columns.forEach((one, index) => {
    vi.spyOn(one, 'getBoundingClientRect').mockReturnValue(rect(index * 100, 0, 100, 500));
  });
  const hours = document.querySelector('[data-hours]');
  if (hours !== null) {
    vi.spyOn(hours, 'getBoundingClientRect').mockReturnValue(rect(0, 0, 64, 500));
  }
  vi.spyOn(stop, 'getBoundingClientRect').mockReturnValue(rect(100, 115, 100, 46));
}

const pointer = (
  target: Element | Window | Document,
  type: string,
  init: Partial<PointerEventInit> = {},
): void => {
  fireEvent(
    target,
    new PointerEvent(type, {
      bubbles: true,
      cancelable: true,
      button: 0,
      pointerId: 1,
      pointerType: 'mouse',
      ...init,
    }),
  );
};

it('lifts by Space, moves by an arrow, says each step, sends the change and gives the focus back', async () => {
  const sent = open('/calendar', withOffice([plain], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  expect(heard()).toContain('Slow Flow is lifted.');
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  await waitFor(() => {
    expect(document.activeElement).toBe(put);
  });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/9:45/);
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/10:00/);
  const repeated = new KeyboardEvent('keydown', {
    key: 'Enter',
    repeat: true,
    bubbles: true,
    cancelable: true,
  });
  put.dispatchEvent(repeated);
  expect(repeated.defaultPrevented).toBe(true);
  expect(sent).toHaveLength(0);
  fireEvent.click(put);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/sessions/change',
    input: {
      studio_id: 'stu_1',
      session_id: 'ses_1',
      day: '2027-01-05',
      plan: { ...plan, time: '10:00', minutes: 60, instructor_id: 'per_2', room_id: 'rom_1' },
      version: 1,
    },
  });
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('makes it longer with Shift and down, and takes it back with Escape without sending', async () => {
  const sent = open('/calendar', withOffice([plain], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown', shiftKey: true });
  expect(heard()).toMatch(/10:45/);
  fireEvent.keyDown(put, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  });
  expect(heard()).toBe('It stays where it was.');
  expect(sent).toHaveLength(0);
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('ses_1');
  });
});

it('moves a private session with its booking, and has no buttons for its length', async () => {
  const booker: Schemas['Me'] = {
    ...manager,
    permissions: [...manager.permissions, { permission: 'bookings.edit' }],
  };
  const priv = session('ses_1', {
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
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
  const sent = open('/calendar', {
    ...withOffice([priv], { '/api/v1/appointments/move-for-client': {} }),
    '/api/v1/me': booker,
    '/api/v1/appointments/options/office': { items: [hour] },
  });
  const bar = await lift();
  expect(heard()).toContain('Slow Flow, One hour is lifted.');
  expect(within(bar).queryByRole('button', { name: 'Shorter' })).toBeNull();
  expect(within(bar).queryByRole('button', { name: 'Longer' })).toBeNull();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.click(put);
  const question = await screen.findByRole('dialog', { name: 'Move Slow Flow, One hour?' });
  fireEvent.click(within(question).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/appointments/move-for-client',
    input: {
      studio_id: 'stu_1',
      booking_id: 'bok_1',
      starts_at: momentOn('America/New_York', { day: '2027-01-05', time: '09:45' }),
      instructor_id: 'per_2',
      version: 1,
    },
  });
});

it('says the problem and nothing of putting back when Undo of a private session is refused as changed meanwhile', async () => {
  const booker: Schemas['Me'] = {
    ...manager,
    permissions: [...manager.permissions, { permission: 'bookings.edit' }],
  };
  const priv = session('ses_1', {
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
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
  const sent = open('/calendar', {
    ...withOffice([priv], {
      '/api/v1/appointments/move-for-client': [{}, refused('changed_meanwhile')],
    }),
    '/api/v1/me': booker,
    '/api/v1/appointments/options/office': { items: [hour] },
  });
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.click(put);
  const question = await screen.findByRole('dialog', { name: 'Move Slow Flow, One hour?' });
  fireEvent.click(within(question).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  fireEvent.click(await screen.findByRole('button', { name: 'Undo' }));
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/appointments/move-for-client',
    input: { version: 2 },
  });
  const words = 'Someone else changed this meanwhile. Look at it again, then repeat it.';
  const alert = await screen.findByRole('alert');
  expect(alert.textContent).toContain(words);
  expect(heard()).toBe(words);
  expect(screen.queryByText(/Put back/)).toBeNull();
});

it('says who is in the way, and putting it down there sends nothing', async () => {
  const second = session('ses_2', {
    when: {
      ...tuesday.when,
      time: '10:00',
      starts_at: '2027-01-05T15:00:00Z',
      ends_at: '2027-01-05T16:00:00Z',
    },
    plan: { ...plan, time: '10:00' },
  });
  const sent = open('/calendar', withOffice([tuesday, second], { '/api/v1/sessions/change': {} }));
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toContain('Bo has Slow Flow then.');
  fireEvent.click(put);
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  });
  expect(heard()).toContain('It stays where it was.');
  expect(sent).toHaveLength(0);
});

it('lifts nothing that is over, cancelled or not the reader’s to plan, and leaves Space to the browser', async () => {
  const over = session('ses_1', {
    when: { ...tuesday.when, ends_at: '2027-01-05T13:00:00Z' },
  });
  open('/calendar', withOffice([over]));
  const overBox = await card();
  overBox.focus();
  const overKey = new KeyboardEvent('keydown', {
    key: ' ',
    bubbles: true,
    cancelable: true,
  });
  overBox.dispatchEvent(overKey);
  expect(overKey.defaultPrevented).toBe(false);
  expect(screen.queryByRole('group', { name: /Move / })).toBeNull();
  fireEvent.click(overBox);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  cleanup();
  const cancelled = session('ses_1', { state: 'cancelled' });
  open('/calendar', withOffice([cancelled]));
  const cancelledBox = await screen.findByRole('button', { name: /Cancelled/ });
  cancelledBox.focus();
  const cancelledKey = new KeyboardEvent('keydown', {
    key: ' ',
    bubbles: true,
    cancelable: true,
  });
  cancelledBox.dispatchEvent(cancelledKey);
  expect(cancelledKey.defaultPrevented).toBe(false);
  expect(screen.queryByRole('group', { name: /Move / })).toBeNull();
  fireEvent.click(cancelledBox);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  cleanup();
  const viewer: Schemas['Me'] = { ...manager, permissions: [{ permission: 'schedule.view' }] };
  open('/calendar', { ...withOffice([tuesday]), '/api/v1/me': viewer });
  const box = await card();
  box.focus();
  const viewerKey = new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true });
  box.dispatchEvent(viewerKey);
  expect(viewerKey.defaultPrevented).toBe(false);
  expect(screen.queryByRole('group', { name: /Move / })).toBeNull();
  fireEvent.click(box);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
});

it('lets the Space that lifted not press Put it here, once', async () => {
  open('/calendar', office);
  await lift();
  const swallowed = new KeyboardEvent('keyup', { key: ' ', bubbles: true, cancelable: true });
  window.dispatchEvent(swallowed);
  expect(swallowed.defaultPrevented).toBe(true);
  const next = new KeyboardEvent('keyup', { key: ' ', bubbles: true, cancelable: true });
  window.dispatchEvent(next);
  expect(next.defaultPrevented).toBe(false);
});

it('goes on to the next week past Sunday and keeps holding the session', async () => {
  const sunday = session('ses_1', {
    when: { ...tuesday.when, day: '2027-01-10', starts_at: '2027-01-10T14:30:00Z' },
  });
  open('/calendar', withOffice([sunday]));
  const box = await screen.findByRole('button', { name: /^9:30 Slow Flow/ });
  box.focus();
  fireEvent.keyDown(box, { key: ' ' });
  const bar = await screen.findByRole('group', { name: /Move Slow Flow/ });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowRight' });
  expect(await screen.findByRole('heading', { name: /Jan 11.*17/ })).toBeTruthy();
  expect(screen.getByRole('group', { name: /Move Slow Flow/ })).toBeTruthy();
  expect(heard()).toMatch(/Mon, Jan 11/);
});

it('closes the panel and shows the bar by Move, asking first about what was typed', async () => {
  open('/calendar', office);
  fireEvent.click(await card());
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  await type('Time', '10:00');
  await press('Move');
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  await press('Close without saving');
  const bar = await screen.findByRole('group', { name: /Move Slow Flow/ });
  expect(screen.queryByRole('complementary')).toBeNull();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  await waitFor(() => {
    expect(document.activeElement).toBe(put);
  });
  cleanup();
  open('/calendar', office);
  fireEvent.click(await card());
  await press('Move');
  expect(await screen.findByRole('group', { name: /Move Slow Flow/ })).toBeTruthy();
  expect(screen.queryByRole('complementary')).toBeNull();
});

it('opens a session by a mouse press under four pixels', async () => {
  open('/calendar', office);
  const stop = await card();
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 122 });
  pointer(window, 'pointerup', { clientX: 150, clientY: 122 });
  fireEvent.click(stop);
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
});

it('moves a session by a mouse, swallows the click after it, and pulls its lower edge', async () => {
  const sent = open('/calendar', withOffice([plain], { '/api/v1/sessions/change': {} }));
  let stop = await card();
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 166 });
  const shown = screen.getByRole('button', { name: /^9:30 Slow Flow/ });
  pointer(window, 'pointerup', { clientX: 150, clientY: 166 });
  fireEvent.click(shown);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: { plan: { time: '10:30', minutes: 60 } },
  });
  expect(screen.queryByRole('complementary')).toBeNull();
  cleanup();
  const pulled = open('/calendar', withOffice([plain], { '/api/v1/sessions/change': {} }));
  stop = await screen.findByRole('button', { name: /^9:30 Slow Flow/ });
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 159 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 207 });
  pointer(window, 'pointerup', { clientX: 150, clientY: 207 });
  await waitFor(() => {
    expect(pulled).toHaveLength(1);
  });
  expect(pulled[0]).toMatchObject({
    input: { plan: { time: '09:30', minutes: 120 } },
  });
});

it('takes a dragged session back with Escape without sending', async () => {
  const sent = open('/calendar', withOffice([plain], { '/api/v1/sessions/change': {} }));
  const stop = await card();
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 166 });
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  pointer(window, 'pointerup', { clientX: 150, clientY: 166 });
  expect(sent).toHaveLength(0);
});

it('lifts a finger after it rests, and prevents its scrolling only then', async () => {
  open('/calendar', office);
  const stop = await card();
  mockGeometry(stop);
  const vibrating = vi.fn();
  Object.defineProperty(navigator, 'vibrate', { configurable: true, value: vibrating });
  vi.useFakeTimers();
  const box = document.querySelector('[data-grid-box]');
  if (box === null) {
    throw new Error('The grid is there.');
  }
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120, pointerId: 2, pointerType: 'touch' });
  pointer(window, 'pointermove', {
    clientX: 150,
    clientY: 130,
    pointerId: 2,
    pointerType: 'touch',
  });
  act(() => {
    vi.advanceTimersByTime(350);
  });
  expect(stop.className).not.toMatch(/lifted/);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120, pointerId: 3, pointerType: 'touch' });
  const before = new Event('touchmove', { bubbles: true, cancelable: true });
  box.dispatchEvent(before);
  expect(before.defaultPrevented).toBe(false);
  act(() => {
    vi.advanceTimersByTime(350);
  });
  expect(vibrating).toHaveBeenCalledWith(12);
  expect(stop.className).toMatch(/lifted/);
  const after = new Event('touchmove', { bubbles: true, cancelable: true });
  box.dispatchEvent(after);
  expect(after.defaultPrevented).toBe(true);
  fireEvent.keyDown(document, { key: 'Escape' });
  pointer(window, 'pointerup', { clientX: 150, clientY: 120, pointerId: 3, pointerType: 'touch' });
});

it('puts it back and says why when the server refuses, seen and heard', async () => {
  open(
    '/calendar',
    withOffice([plain], { '/api/v1/sessions/change': refused('changed_meanwhile') }),
  );
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.click(put);
  const alert = await screen.findByRole('alert');
  const words = 'Someone else changed this meanwhile. Look at it again, then repeat it.';
  expect(alert.textContent).toContain(words);
  expect(heard()).toBe(words);
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: /Move Slow Flow/ })).toBeNull();
  });
  fireEvent.click(within(alert).getByRole('button', { name: 'Close' }));
  expect(screen.queryByRole('alert')).toBeNull();
});

it('does not draw the boxes of the grid again while a session is dragged', async () => {
  open('/calendar', office);
  const stop = await card();
  mockGeometry(stop);
  boxFactsDraws.count = 0;
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 166 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 190 });
  expect(boxFactsDraws.count).toBe(0);
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(boxFactsDraws.count).toBe(0);
});

it('moves a session by a week in the month and has no buttons for its length', async () => {
  const sent = open(
    '/calendar?view=month&day=2027-01-05',
    withOffice([plain], { '/api/v1/sessions/change': {} }),
  );
  const box = await screen.findByRole('button', { name: /Slow Flow/ });
  box.focus();
  fireEvent.keyDown(box, { key: ' ' });
  const bar = await screen.findByRole('group', { name: /Move Slow Flow/ });
  expect(within(bar).queryByRole('button', { name: 'Shorter' })).toBeNull();
  expect(within(bar).getByRole('button', { name: 'A week earlier' })).toBeTruthy();
  expect(within(bar).getByRole('button', { name: 'A week later' })).toBeTruthy();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/Tue, Jan 12/);
  fireEvent.click(put);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({ input: { day: '2027-01-12', plan: { time: '09:30' } } });
});

it('moves a session to another day by a mouse in the month', async () => {
  const sent = open(
    '/calendar?view=month&day=2027-01-05',
    withOffice([plain], { '/api/v1/sessions/change': {} }),
  );
  const stop = await screen.findByRole('button', { name: /Slow Flow/ });
  const cells = [...document.querySelectorAll('[data-day]')];
  cells.forEach((one, index) => {
    vi.spyOn(one, 'getBoundingClientRect').mockReturnValue(
      rect((index % 7) * 100, Math.floor(index / 7) * 100, 100, 100),
    );
  });
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 150 });
  pointer(window, 'pointermove', { clientX: 250, clientY: 150 });
  pointer(window, 'pointerup', { clientX: 250, clientY: 150 });
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({ input: { day: '2027-01-06', plan: { time: '09:30' } } });
});

it('goes to the week of a session that Move picks in the list', async () => {
  open('/calendar?view=list&day=2027-01-05', office);
  fireEvent.click(await screen.findByRole('button', { name: /Slow Flow/ }));
  await press('Move');
  const bar = await screen.findByRole('group', { name: /Move Slow Flow/ });
  expect(screen.queryByRole('complementary')).toBeNull();
  expect(await screen.findByRole('group', { name: 'Tuesday, January 5' })).toBeTruthy();
  await waitFor(() => {
    expect(document.activeElement).toBe(within(bar).getByRole('button', { name: 'Put it here' }));
  });
});

it('goes to the day of a session that Move picks on a narrow month', async () => {
  const real = window.matchMedia.bind(window);
  vi.spyOn(window, 'matchMedia').mockImplementation((query) => {
    const list = real(query);
    if (query === '(max-width: 47.99rem)') {
      vi.spyOn(list, 'matches', 'get').mockReturnValue(true);
    }
    return list;
  });
  open('/calendar?view=month&day=2027-01-05&session=ses_1', office);
  await screen.findByRole('complementary', { name: 'Slow Flow' });
  await press('Move');
  const bar = await screen.findByRole('group', { name: /Move Slow Flow/ });
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  expect(screen.queryByRole('complementary')).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(within(bar).getByRole('button', { name: 'Put it here' }));
  });
});
