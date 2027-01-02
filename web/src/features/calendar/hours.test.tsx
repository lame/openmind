// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager, office, plan, tuesday } from '../../testing/harbour-week.ts';
import { ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
});

type OpenHours = Schemas['OpenHours'];
type Session = Schemas['OfficeSession'];

const bo = { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false };
const anaStaff = { person_id: 'per_3', given_name: 'Ana', family_name: 'Ruiz', published: false };

const option = (id: string, people: readonly string[]): Schemas['OfficeOption'] => ({
  version: 1,
  appointment_option_id: id,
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
    staff: people.map((person_id) => ({ person_id, own_product_id: null })),
  },
});

const options = {
  items: [option('apo_1', ['per_2']), option('apo_2', ['per_3'])],
};

const rules: Schemas['TimeRules'] = {
  notice_minutes: 720,
  days_ahead: 60,
  start_every_minutes: 30,
  most_a_day: null,
  gap_minutes: 0,
  new_clients: 'at_once',
};

const every = (weekday: Schemas['Day'], from: string, until: string, isOpen = true): OpenHours => ({
  on: { type: 'every', weekday },
  from,
  until,
  open: isOpen,
});

const only = (day: string, from: string, until: string, isOpen = true): OpenHours => ({
  on: { type: 'only', day },
  from,
  until,
  open: isOpen,
});

const hoursAnswer = (hours: readonly OpenHours[], version = 3) => ({
  hours,
  hours_version: version,
  rules,
  rules_version: 1,
});

const viewer: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }],
};

const instructor = (person_id: string): Schemas['Me'] => ({
  ...ana,
  person_id,
  permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }],
});

const session = (session_id: string, changes: Partial<Session> = {}): Session => ({
  ...tuesday,
  session_id,
  series_id: null,
  ...changes,
});

const withHours = (
  hours: readonly OpenHours[] = [every('tuesday', '09:00', '11:00')],
  extra: object = {},
  version = 3,
) => ({
  ...office,
  '/api/v1/me': manager,
  '/api/v1/instructors/staff': { items: [bo, anaStaff] },
  '/api/v1/appointments/options/office': options,
  '/api/v1/appointments/hours': hoursAnswer(hours, version),
  '/api/v1/appointments/hours/set': {},
  ...extra,
});

const rect = (left: number, top: number, width: number, height: number): DOMRect =>
  new DOMRect(left, top, width, height);

const HEIGHT = 46;
const FROM = 420;

const at = (minute: number): number => ((minute - FROM) / 60) * HEIGHT;

function mockHours(): void {
  const hours = document.querySelector('[data-hours]');
  if (hours !== null) {
    vi.spyOn(hours, 'getBoundingClientRect').mockReturnValue(rect(0, 0, 64, 500));
  }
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

const mark = (): HTMLElement | null => document.querySelector('[data-planned]');
const valueOf = (label: string): string => screen.getByLabelText<HTMLInputElement>(label).value;
const pickOf = (label: string): string => screen.getByLabelText<HTMLSelectElement>(label).value;
const heard = (): string =>
  screen
    .getAllByRole('status')
    .map((one) => one.textContent)
    .join(' ');

const clickEmpty = async (name: string, minute: number): Promise<void> => {
  const column = await screen.findByRole('group', { name });
  mockHours();
  fireEvent.click(column, { clientX: 150, clientY: at(minute) });
};

const blockNamed = (name: RegExp): Promise<HTMLElement> => screen.findByRole('button', { name });

const mockGeometry = (stop: Element, top = 92, height = 92): void => {
  const columns = [...document.querySelectorAll('[data-column]')];
  columns.forEach((one, index) => {
    vi.spyOn(one, 'getBoundingClientRect').mockReturnValue(rect(index * 100, 0, 100, 500));
  });
  mockHours();
  vi.spyOn(stop, 'getBoundingClientRect').mockReturnValue(rect(100, top, 100, height));
};

it('shows Hours for a planner and for an instructor who gives private sessions, and not for others', async () => {
  open('/calendar', withHours());
  expect(await screen.findByRole('button', { name: 'Hours' })).toBeTruthy();
  cleanup();
  open(
    '/calendar',
    withHours([every('tuesday', '09:00', '11:00')], { '/api/v1/me': instructor('per_2') }),
  );
  expect(await screen.findByRole('button', { name: 'Hours' })).toBeTruthy();
  cleanup();
  open('/calendar', withHours([every('tuesday', '09:00', '11:00')], { '/api/v1/me': viewer }));
  await screen.findByRole('button', { name: /Slow Flow/ });
  expect(screen.queryByRole('button', { name: 'Hours' })).toBeNull();
});

it('shows an instructor only their own hours and shows the usual calendar for somebody else', async () => {
  open(
    '/calendar?hours=per_2',
    withHours([every('tuesday', '09:00', '11:00')], { '/api/v1/me': instructor('per_2') }),
  );
  expect(await blockNamed(/^Free 9:00.*Tuesday, January 5/)).toBeTruthy();
  expect(screen.getByText('Bo Lee')).toBeTruthy();
  expect(screen.queryByLabelText('Hours of')).toBeNull();
  cleanup();
  open('/calendar?hours=per_9', withHours());
  expect(await screen.findByRole('button', { name: /Slow Flow/ })).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Free / })).toBeNull();
});

it('opens the hours of the only teacher in a filter of one, and Done gives back the view', async () => {
  open('/calendar?view=day&day=2027-01-05&by=room&room=rom_1&teacher=per_3', withHours());
  await press('Hours');
  expect(await blockNamed(/^Free /)).toBeTruthy();
  expect(pickOf('Hours of')).toBe('per_3');
  expect(await screen.findByRole('group', { name: 'Wednesday, January 6' })).toBeTruthy();
  await press('Done');
  expect(await screen.findByRole('heading', { name: 'Tue, Jan 5' })).toBeTruthy();
  expect(await screen.findByRole('group', { name: 'Blue room' })).toBeTruthy();
});

it('shows weekly and single blocks with their names, and the sessions of the teacher beside them', async () => {
  const other = session('ses_2', {
    when: {
      ...tuesday.when,
      day: '2027-01-06',
      time: '08:00',
      starts_at: '2027-01-06T13:00:00Z',
      ends_at: '2027-01-06T14:00:00Z',
    },
    plan: { ...plan, time: '08:00', instructor_id: 'per_3' },
  });
  const cancelled = session('ses_3', {
    state: 'cancelled',
    when: { ...tuesday.when, time: '12:00' },
    plan: { ...plan, time: '12:00' },
  });
  open(
    '/calendar?hours=per_2',
    withHours([every('tuesday', '09:00', '11:00'), only('2027-01-06', '13:00', '15:00')], {
      '/api/v1/schedule/office': {
        items: [tuesday, other, cancelled],
        time_zone: 'America/New_York',
      },
    }),
  );
  const tuesdayBlock = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  expect(tuesdayBlock.getAttribute('aria-label')).toMatch(/Every Tuesday/);
  expect(tuesdayBlock.getAttribute('data-reach')).toBe('all');
  expect(tuesdayBlock.className).not.toMatch(/only/);
  const wednesdayBlock = await blockNamed(/^Free 1:00.*Wednesday, January 6/);
  expect(wednesdayBlock.getAttribute('aria-label')).toMatch(/Only January 6/);
  expect(wednesdayBlock.getAttribute('data-reach')).toBe('all');
  expect(wednesdayBlock.className).toMatch(/only/);
  const tuesdayColumn = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(within(tuesdayColumn).getByText('9:30')).toBeTruthy();
  expect(within(tuesdayColumn).getByText('Slow Flow')).toBeTruthy();
  expect(within(tuesdayColumn).queryByRole('button', { name: /Slow Flow/ })).toBeNull();
  expect(within(tuesdayColumn).queryByText('12:00')).toBeNull();
  const wednesdayColumn = await screen.findByRole('group', { name: 'Wednesday, January 6' });
  expect(within(wednesdayColumn).queryByText('8:00')).toBeNull();
});

it('shows a day off with its words and does not stretch the grid to the whole day', async () => {
  open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours([only('2027-01-05', '00:00', '00:00', false)]),
  );
  const column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(column.textContent).toMatch(/not free/i);
  expect(column.textContent).toMatch(/7:00/);
  expect(screen.queryByText('12 AM')).toBeNull();
});

it('sends the not-free line unchanged when weekly hours go on a day off and says they are not on it', async () => {
  const initial = [only('2027-01-05', '00:00', '00:00', false)];
  const added = [...initial, every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [
        hoursAnswer(initial, 3),
        hoursAnswer(added, 4),
        hoursAnswer(initial, 5),
      ],
      '/api/v1/appointments/hours/set': [{}, {}],
    }),
  );
  await press('Add hours');
  await screen.findByRole('complementary', { name: 'Add hours' });
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/appointments/hours/set',
    input: {
      studio_id: 'stu_1',
      person_id: 'per_2',
      version: 3,
      hours: [only('2027-01-05', '00:00', '00:00', false), every('tuesday', '09:00', '11:00')],
    },
  });
  const undo = await screen.findByRole('button', { name: 'Undo' });
  const line = undo.closest('[role="group"]');
  expect(line?.textContent).toMatch(/Bo is free\. Not on January 5\./);
  expect(heard()).toContain('Not on January 5.');
  fireEvent.click(undo);
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/appointments/hours/set',
    input: { version: 4, hours: initial },
  });
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
  const undone = await screen.findByRole('group', { name: /Every Tuesday/ });
  expect(undone.textContent).toContain('Put back.');
  expect(undone.textContent).not.toContain('Not on January 5.');
});

it('says weekly hours are only partly on a day when part of them is taken out', async () => {
  const initial = [only('2027-01-05', '10:00', '11:00', false)];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [
        hoursAnswer(initial, 3),
        hoursAnswer([...initial, every('tuesday', '09:00', '11:00')], 4),
      ],
      '/api/v1/appointments/hours/set': {},
    }),
  );
  await press('Add hours');
  await screen.findByRole('complementary', { name: 'Add hours' });
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  const line = (await screen.findByRole('button', { name: 'Undo' })).closest('[role="group"]');
  expect(line?.textContent).toContain('Only partly on January 5.');
  expect(heard()).toContain('Only partly on January 5.');
});

it('opens new hours by a press in an empty place, marks them, follows what is typed, and sends all lines', async () => {
  const keep = [every('monday', '08:00', '09:00'), only('2027-01-20', '14:00', '15:00')];
  const initial = [...keep, every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours/set': {},
    }),
  );
  await clickEmpty('Tuesday, January 5', 840);
  expect(await screen.findByRole('complementary', { name: 'Add hours' })).toBeTruthy();
  expect(valueOf('From')).toBe('14:00');
  expect(valueOf('Until')).toBe('16:00');
  expect(mark()?.style.top).toBe('322px');
  expect(mark()?.style.height).toBe('92px');
  expect(mark()?.textContent).toMatch(/2:00\s*–\s*4:00/);
  await type('From', '14:30');
  expect(mark()?.style.top).toBe('345px');
  expect(mark()?.textContent).toMatch(/2:30\s*–\s*4:00/);
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/appointments/hours/set',
    input: {
      studio_id: 'stu_1',
      person_id: 'per_2',
      version: 3,
      hours: [...keep, every('tuesday', '09:00', '11:00'), every('tuesday', '14:30', '16:00')],
    },
  });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
});

it('opens new hours by a pull with that span', async () => {
  open(
    '/calendar?hours=per_2&view=week&day=2027-01-04',
    withHours([], { '/api/v1/appointments/hours/set': {} }),
  );
  let column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(600) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(690) });
  expect(mark()?.style.height).toBe('69px');
  pointer(window, 'pointerup', { clientX: 150, clientY: at(690) });
  expect(await screen.findByRole('complementary', { name: 'Add hours' })).toBeTruthy();
  expect(valueOf('From')).toBe('10:00');
  expect(valueOf('Until')).toBe('11:30');
  cleanup();
  open(
    '/calendar?hours=per_2&view=week&day=2027-01-04',
    withHours([], { '/api/v1/appointments/hours/set': {} }),
  );
  column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(600) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(690) });
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(mark()).toBeNull();
  pointer(window, 'pointerup', { clientX: 150, clientY: at(690) });
  expect(screen.queryByRole('complementary')).toBeNull();
});

it('lifts by Space, moves by an arrow, makes it longer by Shift, puts it down and says what happened', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const updated = [every('tuesday', '09:15', '11:30')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer(updated, 4)],
      '/api/v1/appointments/hours/set': {},
    }),
  );
  const block = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  block.focus();
  fireEvent.keyDown(block, { key: ' ' });
  const bar = await screen.findByRole('group', { name: 'Move Free hours' });
  expect(heard()).toContain('Free hours is lifted.');
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  await waitFor(() => {
    expect(document.activeElement).toBe(put);
  });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/9:15/);
  fireEvent.keyDown(put, { key: 'ArrowDown', shiftKey: true });
  expect(heard()).toMatch(/11:30/);
  fireEvent.click(put);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/appointments/hours/set',
    input: {
      studio_id: 'stu_1',
      person_id: 'per_2',
      version: 3,
      hours: [every('tuesday', '09:15', '11:30')],
    },
  });
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: 'Move Free hours' })).toBeNull();
  });
  const line = (await screen.findByRole('button', { name: 'Undo' })).closest('[role="group"]');
  expect(line?.textContent).toMatch(/Every Tuesday/);
  expect(line?.textContent).toMatch(/9:15/);
  expect(line?.textContent).toContain('Bo is free.');
  expect(heard()).toContain('Undo');
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('free:2027-01-05:555');
  });
});

it('takes a lifted block back with Escape without sending', async () => {
  const sent = open('/calendar?hours=per_2&day=2027-01-05', withHours());
  const block = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  block.focus();
  fireEvent.keyDown(block, { key: ' ' });
  const bar = await screen.findByRole('group', { name: 'Move Free hours' });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.keyDown(put, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: 'Move Free hours' })).toBeNull();
  });
  expect(heard()).toBe('It stays where it was.');
  expect(sent).toHaveLength(0);
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('free:2027-01-05:540');
  });
});

it('moves and lengthens by a mouse, swallows the click, and pulls the lower edge', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, { '/api/v1/appointments/hours/set': {} }),
  );
  let stop = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 120 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 166 });
  pointer(window, 'pointerup', { clientX: 150, clientY: 166 });
  fireEvent.click(stop);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: { version: 3, hours: [every('tuesday', '10:00', '12:00')] },
  });
  expect(screen.queryByRole('complementary')).toBeNull();
  cleanup();
  const pulled = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, { '/api/v1/appointments/hours/set': {} }),
  );
  stop = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  mockGeometry(stop);
  pointer(stop, 'pointerdown', { clientX: 150, clientY: 180 });
  pointer(window, 'pointermove', { clientX: 150, clientY: 207 });
  pointer(window, 'pointerup', { clientX: 150, clientY: 207 });
  await waitFor(() => {
    expect(pulled).toHaveLength(1);
  });
  expect(pulled[0]).toMatchObject({
    input: { hours: [every('tuesday', '09:00', '11:30')] },
  });
});

it('lifts by Move in the panel, and moves and lengthens by the buttons of the bar', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, { '/api/v1/appointments/hours/set': {} }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  expect(await screen.findByRole('complementary', { name: 'Bo is free' })).toBeTruthy();
  await press('Move');
  const bar = await screen.findByRole('group', { name: 'Move Free hours' });
  expect(screen.queryByRole('complementary')).toBeNull();
  await waitFor(() => {
    expect(document.activeElement).toBe(within(bar).getByRole('button', { name: 'Put it here' }));
  });
  fireEvent.click(within(bar).getByRole('button', { name: 'Right' }));
  expect(heard()).toMatch(/Wed, Jan 6/);
  fireEvent.click(within(bar).getByRole('button', { name: 'Longer' }));
  expect(heard()).toMatch(/11:15/);
  fireEvent.click(within(bar).getByRole('button', { name: 'Put it here' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: { hours: [every('wednesday', '09:00', '11:15')] },
  });
});

it('makes a weekly block count only on one day from now on, keeping the weekly line', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, { '/api/v1/appointments/hours/set': {} }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  fireEvent.click(screen.getByRole('radio', { name: 'Only January 5' }));
  await type('From', '10:00');
  await type('Until', '12:00');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: {
      hours: [
        every('tuesday', '09:00', '11:00'),
        only('2027-01-05', '09:00', '10:00', false),
        only('2027-01-05', '11:00', '12:00'),
      ],
    },
  });
});

it('takes a block out for one day or for every week, and focuses the grid when it is gone', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer([], 4)],
      '/api/v1/appointments/hours/set': {},
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  fireEvent.click(screen.getByRole('radio', { name: 'Only January 5' }));
  await press('Not free then');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: {
      hours: [every('tuesday', '09:00', '11:00'), only('2027-01-05', '09:00', '11:00', false)],
    },
  });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement?.hasAttribute('data-grid-box')).toBe(true);
  });
  cleanup();
  const everySent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, { '/api/v1/appointments/hours/set': {} }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await press('Not free then');
  await waitFor(() => {
    expect(everySent).toHaveLength(1);
  });
  expect(everySent[0]).toMatchObject({ input: { hours: [] } });
});

it('says until must be after from and never sends it, and reads 00:00 as midnight', async () => {
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours([], { '/api/v1/appointments/hours/set': {} }),
  );
  await press('Add hours');
  await screen.findByRole('complementary', { name: 'Add hours' });
  await type('From', '11:00');
  await type('Until', '10:00');
  await press('Save');
  expect(await screen.findByText('The end has to be after the start.')).toBeTruthy();
  expect(sent).toHaveLength(0);
  await type('From', '20:00');
  await type('Until', '00:00');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    input: { hours: [every('tuesday', '20:00', '00:00')] },
  });
});

it('keeps what was typed when the server says changed_meanwhile, and saves again with the new version and lines', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const updated = [every('tuesday', '09:00', '11:00'), every('wednesday', '08:00', '09:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer(updated, 4)],
      '/api/v1/appointments/hours/set': [refused('changed_meanwhile'), {}],
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '10:00');
  await type('Until', '12:00');
  await press('Save');
  const alert = await screen.findByRole('alert');
  expect(alert.textContent).toContain(
    'Someone else changed these hours meanwhile. You see them as they are now.',
  );
  expect(heard()).toContain('Someone else changed these hours meanwhile.');
  expect(valueOf('From')).toBe('10:00');
  expect(valueOf('Until')).toBe('12:00');
  expect(await screen.findByRole('complementary', { name: 'Bo is free' })).toBeTruthy();
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    input: {
      version: 4,
      hours: [every('wednesday', '08:00', '09:00'), every('tuesday', '10:00', '12:00')],
    },
  });
});

it('closes the panel when its block is gone after changed_meanwhile', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const updated = [every('tuesday', '10:00', '12:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer(updated, 4)],
      '/api/v1/appointments/hours/set': refused('changed_meanwhile'),
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '10:00');
  await type('Until', '12:00');
  await press('Save');
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  expect(sent).toHaveLength(1);
  expect(heard()).toContain('Someone else changed these hours meanwhile.');
});

it('undoes with the lines from before and the version read last', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const updated = [every('tuesday', '10:00', '12:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [
        hoursAnswer(initial, 3),
        hoursAnswer(updated, 4),
        hoursAnswer(initial, 5),
      ],
      '/api/v1/appointments/hours/set': [{}, {}],
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '10:00');
  await type('Until', '12:00');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  const undo = await screen.findByRole('button', { name: 'Undo' });
  fireEvent.click(undo);
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  expect(sent[1]).toMatchObject({
    path: '/api/v1/appointments/hours/set',
    input: { version: 4, hours: initial },
  });
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
  const line = (await screen.findByRole('group', { name: /Every Tuesday/ })).textContent;
  expect(line).toContain('Put back.');
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('free:2027-01-05:540');
  });
});

it('does not undo when someone changed the hours meanwhile', async () => {
  const initial = [every('tuesday', '09:00', '11:00')];
  const updated = [every('tuesday', '10:00', '12:00')];
  const changed = [...updated, every('monday', '08:00', '09:00')];
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer(changed, 4)],
      '/api/v1/appointments/hours/set': {},
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '10:00');
  await type('Until', '12:00');
  await press('Save');
  const undo = await screen.findByRole('button', { name: 'Undo' });
  fireEvent.click(undo);
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Undo' })).toBeNull();
  });
  expect(sent).toHaveLength(1);
  expect(heard()).toContain('Someone else changed these hours meanwhile.');
  expect((await screen.findByRole('alert')).textContent).toContain(
    'Someone else changed these hours meanwhile.',
  );
});

it('asks first when another block is pressed while something is typed', async () => {
  const initial = [every('tuesday', '09:00', '11:00'), every('tuesday', '13:00', '15:00')];
  open('/calendar?hours=per_2&day=2027-01-05', withHours(initial));
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '09:30');
  fireEvent.click(await blockNamed(/^Free 1:00.*Tuesday, January 5/));
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(valueOf('From')).toBe('09:30');
  await press('Close without saving');
  await waitFor(() => {
    expect(valueOf('From')).toBe('13:00');
  });
  expect(screen.getByRole('complementary', { name: 'Bo is free' })).toBeTruthy();
});

it('gives the focus back to the block or the button that opened the panel when it closes', async () => {
  open('/calendar?hours=per_2&day=2027-01-05', withHours());
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  fireEvent.keyDown(document, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement?.getAttribute('data-stop')).toBe('free:2027-01-05:540');
  });
  cleanup();
  open('/calendar?hours=per_2&day=2027-01-05', withHours());
  const add = await screen.findByRole('button', { name: 'Add hours' });
  fireEvent.click(add);
  await screen.findByRole('complementary', { name: 'Add hours' });
  fireEvent.keyDown(document, { key: 'Escape' });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  await waitFor(() => {
    expect(document.activeElement).toBe(add);
  });
});

it('shows a block that counts only on a day that is over with its words and no form', async () => {
  open('/calendar?hours=per_2&day=2027-01-04', withHours([only('2027-01-04', '09:00', '11:00')]));
  const block = await blockNamed(/^Free 9:00.*Monday, January 4/);
  expect(block.getAttribute('data-reach')).toBeNull();
  fireEvent.click(block);
  expect(await screen.findByRole('complementary', { name: 'Bo is free' })).toBeTruthy();
  expect(screen.getByText('This time is over.')).toBeTruthy();
  expect(screen.queryByLabelText('From')).toBeNull();
});

it('sends nothing more on a second Enter while the block is being sent', async () => {
  let resolve: (answer: unknown) => void = () => undefined;
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours([every('tuesday', '09:00', '11:00')], {
      '/api/v1/appointments/hours/set': new Promise((done) => {
        resolve = done;
      }),
    }),
  );
  const block = await blockNamed(/^Free 9:00.*Tuesday, January 5/);
  block.focus();
  fireEvent.keyDown(block, { key: ' ' });
  const bar = await screen.findByRole('group', { name: 'Move Free hours' });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.click(put);
  fireEvent.click(put);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  resolve({});
  await waitFor(() => {
    expect(screen.queryByRole('group', { name: 'Move Free hours' })).toBeNull();
  });
  expect(sent).toHaveLength(1);
});

it('sends once when Not free then is pressed twice while it is being sent', async () => {
  let resolve: (answer: unknown) => void = () => undefined;
  const sent = open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours([every('tuesday', '09:00', '11:00')], {
      '/api/v1/appointments/hours/set': new Promise((done) => {
        resolve = done;
      }),
    }),
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  const remove = await screen.findByRole('button', { name: 'Not free then' });
  fireEvent.click(remove);
  fireEvent.click(remove);
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  resolve({});
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  expect(sent).toHaveLength(1);
});

it('shows why the hours could not be read instead of loading for ever', async () => {
  open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours([], { '/api/v1/appointments/hours': refused('not_allowed') }),
  );
  expect((await screen.findByRole('alert')).textContent).toContain('This is not open to you.');
  expect(screen.getByRole('button', { name: 'Try again' })).toBeTruthy();
  await waitFor(() => {
    expect(screen.queryByText('One moment…')).toBeNull();
  });
  expect(screen.queryByRole('button', { name: /^Free / })).toBeNull();
});

it('says the hours changed when a block is gone after a fresh read from elsewhere', async () => {
  let notify: (() => void) | undefined;
  const initial = [every('tuesday', '09:00', '11:00')];
  const moved = [every('tuesday', '10:00', '12:00')];
  open(
    '/calendar?hours=per_2&day=2027-01-05',
    withHours(initial, {
      '/api/v1/appointments/hours': [hoursAnswer(initial, 3), hoursAnswer(moved, 4)],
    }),
    {
      listen: (onChange) => {
        notify = onChange;
        return () => undefined;
      },
      chance: () => 0,
    },
  );
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  await type('From', '09:30');
  await waitFor(() => {
    expect(notify).toBeDefined();
  });
  act(() => {
    notify?.();
  });
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
  expect((await screen.findByRole('alert')).textContent).toContain(
    'Someone else changed these hours meanwhile.',
  );
  expect(heard()).toContain('Someone else changed these hours meanwhile.');
});

it('marks a block only once its typed times differ from it, and new hours at once', async () => {
  open('/calendar?hours=per_2&day=2027-01-05', withHours());
  fireEvent.click(await blockNamed(/^Free 9:00.*Tuesday, January 5/));
  await screen.findByRole('complementary', { name: 'Bo is free' });
  expect(mark()).toBeNull();
  await type('From', '09:30');
  await waitFor(() => {
    expect(mark()).not.toBeNull();
  });
  cleanup();
  open('/calendar?hours=per_2&day=2027-01-05', withHours());
  await press('Add hours');
  await screen.findByRole('complementary', { name: 'Add hours' });
  await waitFor(() => {
    expect(mark()).not.toBeNull();
  });
});
