// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { momentOn } from '../../domain/days.ts';
import { bay, manager, office, plan, tuesday } from '../../testing/harbour-week.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(() => {
  vi.restoreAllMocks();
  cleanup();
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

const clickEmpty = async (name: string, minute: number): Promise<void> => {
  const column = await screen.findByRole('group', { name });
  mockHours();
  fireEvent.click(column, { clientX: 150, clientY: at(minute) });
};

const panel = () => screen.getByRole('complementary');
const mark = () => document.querySelector<HTMLElement>('[data-planned]');
const valueOf = (label: string): string => screen.getByLabelText<HTMLInputElement>(label).value;
const pickOf = (label: string): string => screen.getByLabelText<HTMLSelectElement>(label).value;

const slowFlow: Schemas['ServiceInfo'] = {
  service_id: 'svc_1',
  slug: 'slow-flow',
  kind: 'class',
  copy: { en: { name: 'Slow Flow', summary: 'A calm class.', description: '' } },
  minutes: 60,
  default_capacity: 10,
  delivery: 'in_person',
  version: 2,
};

const pilates: Schemas['ServiceInfo'] = {
  ...slowFlow,
  service_id: 'svc_2',
  slug: 'mat-pilates',
  copy: { en: { name: 'Mat Pilates', summary: '', description: '' } },
  minutes: 45,
  default_capacity: 12,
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

const eve: Schemas['PersonLine'] = {
  person_id: 'per_5',
  given_name: 'Eve',
  family_name: 'Hill',
  email: 'eve@example.com',
  phone: null,
  tag_ids: [],
  archived: false,
};

const booker: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'bookings.edit' },
    { permission: 'people.view' },
  ],
};

const viewer: Schemas['Me'] = {
  ...ana,
  person_id: 'per_2',
  permissions: [{ permission: 'schedule.view', studio_id: 'stu_1' }],
};

const withOptions = (extra: object = {}) => ({
  ...office,
  '/api/v1/appointments/options/office': { items: [hour] },
  '/api/v1/people': { items: [eve] },
  '/api/v1/appointments/book-for-client': {
    booking_id: 'bok_1',
    state: 'booked',
    kept_until: null,
  },
  ...extra,
});

it('opens the form at the day and half hour of an empty place, marks it, follows another time and shows a clash', async () => {
  open('/calendar?view=day&day=2027-01-05', office);
  await clickEmpty('Bo Lee', 540);
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(valueOf('Day')).toBe('2027-01-05');
  expect(valueOf('Time')).toBe('09:00');
  expect(pickOf('How often')).toBe('once');
  expect(mark()).not.toBeNull();
  expect(mark()?.style.top).toBe('92px');
  expect(mark()?.textContent).toContain('Slow Flow');
  expect(mark()?.textContent).toContain('Bo has Slow Flow then.');
  expect(within(panel()).getByText('Bo has Slow Flow then.')).toBeTruthy();
  await type('Time', '11:00');
  expect(mark()?.style.top).toBe('184px');
  expect(mark()?.textContent).toContain('Slow Flow');
  expect(mark()?.textContent).not.toContain('Bo has Slow Flow then.');
});

it('pulls a span, stops it with Escape, and does not open a session that a pull ends on', async () => {
  open('/calendar?view=week&day=2027-01-04', office);
  let column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(660) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(750) });
  expect(mark()).not.toBeNull();
  expect(mark()?.style.top).toBe('184px');
  expect(mark()?.style.height).toBe('69px');
  pointer(window, 'pointerup', { clientX: 150, clientY: at(750) });
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(valueOf('Time')).toBe('11:00');
  expect(valueOf('Minutes')).toBe('90');
  cleanup();
  open('/calendar?view=week&day=2027-01-04', office);
  column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(660) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(750) });
  expect(mark()).not.toBeNull();
  fireEvent.keyDown(document, { key: 'Escape' });
  expect(mark()).toBeNull();
  pointer(window, 'pointerup', { clientX: 150, clientY: at(750) });
  fireEvent.click(column, { clientX: 150, clientY: at(660) });
  expect(screen.queryByRole('complementary')).toBeNull();
  cleanup();
  open('/calendar?view=week&day=2027-01-04', office);
  column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  const session = await screen.findByRole('button', { name: /^9:30 Slow Flow/ });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(645) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(570) });
  pointer(session, 'pointerup', { clientX: 150, clientY: at(570) });
  fireEvent.click(session);
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(screen.queryByRole('complementary', { name: 'Slow Flow' })).toBeNull();
  expect(valueOf('Time')).toBe('09:30');
  expect(valueOf('Minutes')).toBe('75');
});

it('fills the teacher or room of the column, and takes the usual ones only when they are free', async () => {
  open('/calendar?view=day&day=2027-01-05', office);
  await clickEmpty('Bo Lee', 660);
  expect(await screen.findByRole('complementary')).toBeTruthy();
  expect(pickOf('Instructor')).toBe('per_2');
  expect(pickOf('Room')).toBe('rom_1');
  cleanup();
  open('/calendar?view=day&day=2027-01-05&by=room', office);
  await clickEmpty('Blue room', 660);
  expect(await screen.findByRole('complementary')).toBeTruthy();
  expect(pickOf('Room')).toBe('rom_1');
  expect(pickOf('Instructor')).toBe('per_2');
  cleanup();
  open('/calendar?view=week&day=2027-01-04', office);
  await clickEmpty('Wednesday, January 6', 660);
  expect(await screen.findByRole('complementary')).toBeTruthy();
  expect(pickOf('Instructor')).toBe('per_2');
  expect(pickOf('Room')).toBe('rom_1');
  cleanup();
  open('/calendar?view=week&day=2027-01-04', office);
  await clickEmpty('Tuesday, January 5', 570);
  expect(await screen.findByRole('complementary')).toBeTruthy();
  expect(pickOf('Instructor')).toBe('');
  expect(pickOf('Room')).toBe('');
});

it('keeps the minutes of a span and the day and time typed when another class is chosen', async () => {
  open('/calendar?view=week&day=2027-01-04', {
    ...office,
    '/api/v1/services': { items: [slowFlow, pilates] },
  });
  const column = await screen.findByRole('group', { name: 'Tuesday, January 5' });
  mockHours();
  pointer(column, 'pointerdown', { clientX: 150, clientY: at(660) });
  pointer(window, 'pointermove', { clientX: 150, clientY: at(750) });
  pointer(window, 'pointerup', { clientX: 150, clientY: at(750) });
  expect(await screen.findByRole('complementary')).toBeTruthy();
  expect(valueOf('Minutes')).toBe('90');
  await type('Day', '2027-01-08');
  await type('Time', '14:00');
  fireEvent.change(screen.getByLabelText('What'), { target: { value: 'class:svc_2' } });
  expect(valueOf('Minutes')).toBe('90');
  expect(valueOf('Day')).toBe('2027-01-08');
  expect(valueOf('Time')).toBe('14:00');
  expect(valueOf('Places in the room')).toBe('12');
  expect(mark()?.textContent).toContain('Mat Pilates');
});

it('asks for the client of a private session and sends book-for-client, and keeps them to their rights', async () => {
  const sent = open('/calendar', withOptions({ '/api/v1/me': booker }));
  await press('Book a private session');
  expect(await screen.findByRole('complementary', { name: 'Book a private session' })).toBeTruthy();
  expect(screen.getByRole('option', { name: 'Slow Flow, One hour' })).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'Slow Flow' })).toBeNull();
  expect(screen.queryByLabelText('How often')).toBeNull();
  await type('Name, email or phone', 'Eve');
  await press('Search');
  await press('Choose');
  await type('Time', '10:00');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/appointments/book-for-client');
  });
  expect(sent.at(-1)?.input).toMatchObject({
    studio_id: 'stu_1',
    person_id: 'per_5',
    appointment_option_id: 'apo_1',
    instructor_id: 'per_2',
    starts_at: momentOn('America/New_York', { day: '2027-01-05', time: '10:00' }),
    pass_id: null,
    pays_at_desk: false,
    client_place_id: null,
  });
  cleanup();
  open('/calendar', withOptions({ '/api/v1/me': manager }));
  await press('Plan a class');
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(screen.getByRole('option', { name: 'Slow Flow' })).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'Slow Flow, One hour' })).toBeNull();
});

it('copies a class at the next free time with the same plan, and sends sessions/create', async () => {
  const sent = open('/calendar?view=week&day=2027-01-04&session=ses_1', {
    ...office,
    '/api/v1/sessions/create': { session_id: 'ses_2' },
  });
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  await press('Copy');
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(pickOf('How often')).toBe('once');
  expect(valueOf('Day')).toBe('2027-01-05');
  expect(valueOf('Time')).toBe('10:30');
  expect(valueOf('Minutes')).toBe('60');
  expect(pickOf('Instructor')).toBe('per_2');
  expect(pickOf('Room')).toBe('rom_1');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  expect(sent[0]).toMatchObject({
    path: '/api/v1/sessions/create',
    input: {
      studio_id: 'stu_1',
      service_id: 'svc_1',
      day: '2027-01-05',
      draft: false,
      plan: {
        time: '10:30',
        minutes: 60,
        capacity: 10,
        online_capacity: 0,
        room_id: 'rom_1',
        instructor_id: 'per_2',
      },
    },
  });
  expect(screen.getByRole('status').textContent).toMatch(
    /Slow Flow is planned: Tuesday, January 5/,
  );
});

it('leaves the next form open when the one before it is only now saved', async () => {
  let saved: (answer: unknown) => void = () => undefined;
  const sent = open('/calendar?view=week&day=2027-01-04&session=ses_1', {
    ...office,
    '/api/v1/sessions/create': new Promise((resolve) => {
      saved = resolve;
    }),
  });
  await press('Copy');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  await press(/^9:30 Slow Flow/);
  await press('Copy');
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  saved({ session_id: 'ses_2' });
  await waitFor(() => {
    expect(screen.getByText(/Slow Flow.*10:30.*11:30/, { selector: '[role=status]' })).toBeTruthy();
  });
  expect(screen.getByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
});

it('copies a private session with its client already known', async () => {
  const priv = {
    ...tuesday,
    appointment_option_id: 'apo_1',
    client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
    when: {
      day: '2027-01-06',
      time: '10:00',
      starts_at: '2027-01-06T15:00:00Z',
      ends_at: '2027-01-06T16:00:00Z',
    },
    plan: { ...plan, time: '10:00' },
  };
  const sent = open('/calendar?view=week&day=2027-01-04&session=ses_1', {
    ...withOptions({ '/api/v1/me': booker }),
    '/api/v1/schedule/office': { items: [priv], time_zone: 'America/New_York' },
  });
  expect(await screen.findByRole('complementary', { name: 'Slow Flow, One hour' })).toBeTruthy();
  await press('Copy');
  expect(await screen.findByRole('complementary', { name: 'Book a private session' })).toBeTruthy();
  expect(screen.queryByLabelText('Name, email or phone')).toBeNull();
  expect(within(panel()).getByText('Eve Hill')).toBeTruthy();
  expect(pickOf('What')).toBe('private:apo_1');
  expect(valueOf('Time')).toBe('11:00');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.path).toBe('/api/v1/appointments/book-for-client');
  });
  expect(sent.at(-1)?.input).toMatchObject({
    person_id: 'per_5',
    appointment_option_id: 'apo_1',
    instructor_id: 'per_2',
    starts_at: momentOn('America/New_York', { day: '2027-01-06', time: '11:00' }),
  });
});

it('asks first when a session is opened while something is typed, and opens from the address', async () => {
  open('/calendar', office);
  await press('Plan a class');
  await screen.findByRole('complementary', { name: 'Plan a class' });
  await type('Time', '18:00');
  fireEvent.click(await screen.findByRole('button', { name: /^9:30 Slow Flow/ }));
  expect(await screen.findByRole('button', { name: 'Keep typing' })).toBeTruthy();
  expect(within(panel()).getByLabelText('Time')).toHaveProperty('value', '18:00');
  await press('Close without saving');
  expect(await screen.findByRole('complementary', { name: 'Slow Flow' })).toBeTruthy();
  expect(screen.queryByRole('complementary', { name: 'Plan a class' })).toBeNull();
  cleanup();
  open('/calendar?do=add', office);
  expect(await screen.findByRole('complementary', { name: 'Plan a class' })).toBeTruthy();
  expect(valueOf('Time')).toBe('09:00');
});

it('asks before another studio takes away what is being planned', async () => {
  const annex = { ...bay, studio: { ...bay.studio, studio_id: 'stu_2', name: 'Annex' } };
  open('/calendar', { ...office, '/api/v1/places': { items: [bay, annex] } });
  await press('Plan a class');
  await type('Time', '18:00');
  fireEvent.change(screen.getByLabelText('Studio'), { target: { value: 'stu_2' } });
  await press('Close without saving');
  await waitFor(() => {
    expect(screen.queryByRole('complementary')).toBeNull();
  });
});

it('does nothing when someone without a right to plan presses an empty place', async () => {
  open('/calendar?view=week&day=2027-01-04', { ...office, '/api/v1/me': viewer });
  await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(screen.queryByRole('button', { name: 'Plan a class' })).toBeNull();
  await clickEmpty('Tuesday, January 5', 600);
  expect(screen.queryByRole('complementary')).toBeNull();
  expect(mark()).toBeNull();
  cleanup();
  open('/calendar?do=add', { ...office, '/api/v1/me': viewer });
  await screen.findByRole('group', { name: 'Tuesday, January 5' });
  expect(screen.queryByRole('complementary')).toBeNull();
});

it('gives the focus back to the button that opened it, or to the grid', async () => {
  open('/calendar', office);
  await press('Plan a class');
  await screen.findByLabelText('Time');
  fireEvent.keyDown(document, { key: 'Escape' });
  await waitFor(() => {
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Plan a class' }));
  });
  cleanup();
  open('/calendar?view=week&day=2027-01-04', office);
  await clickEmpty('Tuesday, January 5', 660);
  await screen.findByLabelText('Time');
  fireEvent.keyDown(document, { key: 'Escape' });
  await waitFor(() => {
    expect(document.activeElement?.hasAttribute('data-grid-box')).toBe(true);
  });
});
