// @vitest-environment happy-dom
import { act, cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { bay, manager, office, tuesday } from '../../testing/harbour-week.ts';
import { NEVER, ana, open, press, refused, type } from '../../testing/screen.tsx';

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
  vi.restoreAllMocks();
  cleanup();
});

type OpenHours = Schemas['OpenHours'];
type Session = Schemas['OfficeSession'];

const bo = { person_id: 'per_2', given_name: 'Bo', family_name: 'Lee', published: false };
const anaStaff = { person_id: 'per_3', given_name: 'Ana', family_name: 'Ruiz', published: false };

const booker: Schemas['Me'] = {
  ...ana,
  permissions: [
    { permission: 'schedule.view' },
    { permission: 'bookings.edit' },
    { permission: 'people.view' },
  ],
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

const option: Schemas['OfficeOption'] = {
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
    staff: [
      { person_id: 'per_2', own_product_id: null },
      { person_id: 'per_3', own_product_id: null },
    ],
  },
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

const plain: Session = { ...tuesday, series_id: null };

const privateSession = (changes: Partial<Session> = {}): Session => ({
  ...plain,
  appointment_option_id: 'apo_1',
  client: { booking_id: 'bok_1', person_id: 'per_5', given_name: 'Eve', family_name: 'Hill' },
  ...changes,
});

const hoursPath = (who: string): string =>
  `/api/v1/appointments/hours?studio_id=stu_1&person_id=${who}`;

const hoursAt = (who: string, hours: readonly OpenHours[]): Record<string, unknown> => ({
  [hoursPath(who)]: { hours, hours_version: 1 },
});

const answersFor = (extra: object = {}) => ({
  ...office,
  '/api/v1/me': booker,
  '/api/v1/instructors/staff': { items: [bo, anaStaff] },
  '/api/v1/appointments/options/office': { items: [option] },
  '/api/v1/people': { items: [eve] },
  ...extra,
});

const withOffice = (items: readonly Session[], extra: object = {}) =>
  answersFor({
    '/api/v1/schedule/office': { items, time_zone: 'America/New_York' },
    ...extra,
  });

const bandsIn = (column: string): readonly HTMLElement[] => [
  ...document.querySelectorAll<HTMLElement>(`[data-column="${column}"] [data-not-free]`),
];

const topAndHeight = (band: HTMLElement): readonly [string, string] => [
  band.style.top,
  band.style.height,
];

const card = async (): Promise<HTMLElement> =>
  screen.findByRole('button', { name: /^9:30 Slow Flow/ });

const lift = async (): Promise<HTMLElement> => {
  const box = await card();
  box.focus();
  fireEvent.keyDown(box, { key: ' ' });
  return screen.findByRole('group', { name: /Move / });
};

const heard = (): string => screen.getByRole('status').textContent;

const openPrivatePlan = async (): Promise<HTMLElement> => {
  await press('Book a private session');
  const panel = await screen.findByRole('complementary', { name: 'Book a private session' });
  await type('Name, email or phone', 'Eve');
  await press('Search');
  await press('Choose');
  await screen.findByLabelText('With whom');
  return panel;
};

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

it('hatches the week for the planned private session’s teacher, and follows another teacher', async () => {
  const reads: string[] = [];
  open(
    '/calendar?view=week&day=2027-01-04',
    withOffice([], {
      ...hoursAt('per_2', [every('tuesday', '09:00', '11:00')]),
      ...hoursAt('per_3', [every('wednesday', '12:00', '14:00')]),
    }),
    {
      onRead: (path) => {
        reads.push(path);
      },
    },
  );
  await openPrivatePlan();
  await waitFor(() => {
    expect(bandsIn('day:2027-01-05').map(topAndHeight)).toEqual([
      ['0px', '92px'],
      ['184px', '460px'],
    ]);
  });
  expect(bandsIn('day:2027-01-04').map(topAndHeight)).toEqual([['0px', '644px']]);
  expect(reads.filter((one) => one.startsWith('/api/v1/appointments/hours'))).toEqual([
    hoursPath('per_2'),
  ]);
  fireEvent.change(screen.getByLabelText('With whom'), { target: { value: 'per_3' } });
  await waitFor(() => {
    expect(bandsIn('day:2027-01-06').map(topAndHeight)).toEqual([
      ['0px', '230px'],
      ['322px', '322px'],
    ]);
  });
  expect(bandsIn('day:2027-01-05').map(topAndHeight)).toEqual([['0px', '644px']]);
});

it('hatches nothing while a class is being planned', async () => {
  open(
    '/calendar?view=week&day=2027-01-04',
    withOffice([], {
      '/api/v1/me': manager,
      ...hoursAt('per_2', [every('tuesday', '09:00', '11:00')]),
    }),
  );
  await press('Plan a class');
  await screen.findByRole('complementary', { name: 'Plan a class' });
  await screen.findByLabelText('Time');
  expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
});

it('hatches while a private session is lifted, and takes it away with Escape', async () => {
  open(
    '/calendar',
    withOffice([privateSession()], hoursAt('per_2', [every('tuesday', '09:00', '11:00')])),
  );
  expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
  const bar = await lift();
  await waitFor(() => {
    expect(document.querySelectorAll('[data-not-free]').length).toBeGreaterThan(0);
  });
  fireEvent.keyDown(within(bar).getByRole('button', { name: 'Put it here' }), { key: 'Escape' });
  await waitFor(() => {
    expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
  });
});

it('takes the hatching away when a private session is put down', async () => {
  const sent = open(
    '/calendar',
    withOffice([privateSession()], {
      '/api/v1/appointments/move-for-client': {},
      ...hoursAt('per_2', [every('tuesday', '09:00', '11:00')]),
    }),
  );
  const bar = await lift();
  await waitFor(() => {
    expect(document.querySelectorAll('[data-not-free]').length).toBeGreaterThan(0);
  });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  fireEvent.click(put);
  const dialog = await screen.findByRole('dialog', { name: /Move / });
  fireEvent.click(within(dialog).getByRole('button', { name: 'Move' }));
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  await waitFor(() => {
    expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
  });
});

it('does not hatch a class whose teacher has hours', async () => {
  open(
    '/calendar',
    withOffice([plain], {
      '/api/v1/me': manager,
      ...hoursAt('per_2', [every('tuesday', '09:00', '11:00')]),
    }),
  );
  await lift();
  expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
});

it('hatches by teacher only in the column of that teacher in the day view', async () => {
  open(
    '/calendar?view=day&day=2027-01-05&by=teacher',
    withOffice([privateSession()], hoursAt('per_2', [every('tuesday', '09:00', '11:00')])),
  );
  await lift();
  await waitFor(() => {
    expect(bandsIn('teacher:per_2')).toHaveLength(2);
  });
  expect(bandsIn('teacher:per_3')).toHaveLength(0);
});

it('hatches all the columns of rooms in the day view', async () => {
  const twoRooms = {
    ...bay,
    rooms: [
      ...bay.rooms,
      { room_id: 'rom_2', location_id: 'loc_1', name: 'Red room', capacity: 8, version: 1 },
    ],
  };
  open(
    '/calendar?view=day&day=2027-01-05&by=room',
    withOffice([privateSession()], {
      '/api/v1/places': { items: [twoRooms] },
      ...hoursAt('per_2', [every('tuesday', '09:00', '11:00')]),
    }),
  );
  await lift();
  await waitFor(() => {
    expect(bandsIn('room:rom_1')).toHaveLength(2);
  });
  expect(bandsIn('room:rom_2')).toHaveLength(2);
});

it('hatches a single day that differs, and a day without hours whole', async () => {
  const weekdays = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'] as const;
  open(
    '/calendar',
    withOffice([privateSession()], {
      ...hoursAt('per_2', [
        ...weekdays.map((day) => every(day, '09:00', '17:00')),
        only('2027-01-05', '12:00', '13:00', false),
      ]),
    }),
  );
  await lift();
  await waitFor(() => {
    expect(bandsIn('day:2027-01-05')).toHaveLength(3);
  });
  expect(bandsIn('day:2027-01-05').map(topAndHeight)).toEqual([
    ['0px', '92px'],
    ['230px', '46px'],
    ['460px', '184px'],
  ]);
  expect(bandsIn('day:2027-01-04').map(topAndHeight)).toEqual([
    ['0px', '92px'],
    ['460px', '184px'],
  ]);
  expect(bandsIn('day:2027-01-10').map(topAndHeight)).toEqual([['0px', '644px']]);
});

it('says in the plan panel when a planned private session is outside its teacher’s hours', async () => {
  open(
    '/calendar?view=week&day=2027-01-04',
    withOffice([], hoursAt('per_2', [every('tuesday', '10:00', '12:00')])),
  );
  const panel = await openPrivatePlan();
  expect(await within(panel).findByText("This is outside of Bo's hours.")).toBeTruthy();
  await type('Time', '10:00');
  await waitFor(() => {
    expect(within(panel).queryByText("This is outside of Bo's hours.")).toBeNull();
  });
});

it('says in the bar and the live region when a held private session is outside its teacher’s hours', async () => {
  open(
    '/calendar',
    withOffice([privateSession()], hoursAt('per_2', [every('tuesday', '10:00', '12:00')])),
  );
  const bar = await lift();
  expect(await within(bar).findByText("This is outside of Bo's hours.")).toBeTruthy();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  await waitFor(() => {
    expect(heard()).toContain("This is outside of Bo's hours.");
  });
});

it('says in the live region of the place it moved to once the hours arrive', async () => {
  let answerHours: (value: unknown) => void = () => undefined;
  const hours = new Promise((resolve) => {
    answerHours = resolve;
  });
  open(
    '/calendar',
    withOffice([privateSession()], {
      [hoursPath('per_2')]: hours,
    }),
  );
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/9:45/);
  expect(heard()).not.toContain("outside of Bo's hours");
  await act(async () => {
    answerHours({ hours: [every('tuesday', '10:00', '12:00')], hours_version: 1 });
    await Promise.resolve();
  });
  await waitFor(() => {
    expect(heard()).toContain("This is outside of Bo's hours.");
  });
});

it('hatches the whole week when the teacher has no hours', async () => {
  open('/calendar', withOffice([privateSession()], hoursAt('per_2', [])));
  await lift();
  await waitFor(() => {
    expect(bandsIn('day:2027-01-05')).toHaveLength(1);
  });
  expect(bandsIn('day:2027-01-05').map(topAndHeight)).toEqual([['0px', '644px']]);
  expect(bandsIn('day:2027-01-04').map(topAndHeight)).toEqual([['0px', '644px']]);
});

it('hatches nothing while the hours are not read, and still moves the held session', async () => {
  open('/calendar', withOffice([privateSession()], { '/api/v1/appointments/hours': NEVER }));
  const bar = await lift();
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  expect(heard()).toMatch(/9:45/);
  expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
});

it('hatches nothing when the hours are refused, and still moves the held session', async () => {
  const reads: string[] = [];
  open(
    '/calendar',
    withOffice([privateSession()], { '/api/v1/appointments/hours': refused('not_allowed') }),
    {
      onRead: (path) => {
        reads.push(path);
      },
    },
  );
  const bar = await lift();
  await waitFor(() => {
    expect(reads.some((one) => one.startsWith('/api/v1/appointments/hours'))).toBe(true);
  });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  fireEvent.keyDown(put, { key: 'ArrowDown' });
  await waitFor(() => {
    expect(heard()).toMatch(/9:45/);
  });
  expect(document.querySelectorAll('[data-not-free]')).toHaveLength(0);
});

it('does not draw the boxes of the grid again while a held private session is moved', async () => {
  open(
    '/calendar',
    withOffice([privateSession()], hoursAt('per_2', [every('tuesday', '09:00', '11:00')])),
  );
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

it('does not measure another teacher by the hours of the one before', async () => {
  const said: string[] = [];
  open(
    '/calendar?view=day&day=2027-01-05&by=teacher',
    withOffice([privateSession()], {
      ...hoursAt('per_2', [every('tuesday', '12:00', '14:00')]),
      ...hoursAt('per_3', [every('tuesday', '09:00', '11:00')]),
    }),
  );
  const bar = await lift();
  expect(await within(bar).findByText("This is outside of Bo's hours.")).toBeTruthy();
  const watch = new MutationObserver(() => {
    said.push(heard());
  });
  watch.observe(screen.getByRole('status'), {
    characterData: true,
    childList: true,
    subtree: true,
  });
  const put = within(bar).getByRole('button', { name: 'Put it here' });
  const way = bandsIn('teacher:per_2').length > 0 ? ['ArrowRight', 'ArrowLeft'] : [];
  for (const key of way) {
    fireEvent.keyDown(put, { key });
    await act(async () => Promise.resolve());
  }
  watch.disconnect();
  expect(said.some((one) => one.includes('Ana'))).toBe(true);
  expect(said.filter((one) => one.includes("outside of Ana's hours"))).toEqual([]);
});
