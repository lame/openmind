import { expect, it } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import {
  aFutureDay,
  book,
  type Cast,
  classOn,
  listAt,
  localDay,
  localTime,
  makeClient,
  makeService,
  type Person,
  plan,
  publishWaiver,
  soon,
  type Waiver,
  withQuery,
} from './cast.ts';

interface DeskScene {
  readonly cast: Cast;
  readonly desk: Person;
  readonly service_id: string;
  readonly walkin: string;
  readonly second: string;
  readonly form: Waiver;
}

interface Sale {
  readonly order: string;
  readonly line: string;
  readonly payment: string;
}

async function openDesk(cast: Cast): Promise<DeskScene> {
  const desk = await cast.hires('Dana', 'front_desk');
  const service_id = await makeService(cast.owner, { name: 'Desk morning' });
  const form = await publishWaiver(cast, service_id, 'Desk waiver');
  const walkin = await makeClient(desk, 'Willa', 'willa.walkin@example.com');
  const second = await makeClient(desk, 'Wren', 'wren.waiting@example.com');
  await cast.owner.post('/api/v1/passes/give', {
    person_id: second,
    product_id: cast.product_id,
  });
  return { cast, desk, service_id, walkin, second, form };
}

async function cashExpected(desk: Person, studio_id: string): Promise<number> {
  const drawer = await desk.get('/api/v1/money/cash', { studio_id });
  return numberAt(drawer, 'expected');
}

async function notePaper(scene: DeskScene): Promise<void> {
  const { cast, desk, walkin, form } = scene;
  await desk.post('/api/v1/people/forms/on-paper', {
    studio_id: cast.studio_id,
    person_id: walkin,
    form_id: form.form_id,
    edition: form.edition,
  });
  const forms = await desk.get('/api/v1/people/forms', {
    studio_id: cast.studio_id,
    person_id: walkin,
  });
  expect(listAt(forms, 'missing')).toEqual([]);
  expect(at(forms, ['signed', 0, 'on_paper'])).toBe(true);
}

async function sellPack(scene: DeskScene): Promise<Sale> {
  const { cast, desk, walkin } = scene;
  const start = await desk.post('/api/v1/desk/sale/start', {
    studio_id: cast.studio_id,
    buyer_id: walkin,
    lines: [{ product_id: cast.product_id }],
  });
  const order = textAt(start, 'order_id');
  expect(at(start, ['state'])).toBe('open');
  expect(numberAt(start, 'subtotal')).toBe(15_000);
  expect(numberAt(start, 'tax')).toBe(0);
  expect(numberAt(start, 'total')).toBe(15_000);
  const paid = await desk.post('/api/v1/desk/sale/pay', {
    order_id: order,
    payments: [{ with: 'cash', amount: 15_000 }],
  });
  expect(at(paid, ['state'])).toBe('paid');
  const read = await desk.get('/api/v1/desk/sale', { order_id: order });
  expect(at(read, ['state'])).toBe('paid');
  expect(numberAt(read, 'total')).toBe(15_000);
  const passes = await desk.get('/api/v1/people/passes', { person_id: walkin });
  expect(numberAt(passes, 'items', 0, 'left')).toBe(10);
  return {
    order,
    line: textAt(read, 'lines', 0, 'order_line_id'),
    payment: textAt(read, 'payments', 0, 'payment_id'),
  };
}

async function firstBooked(scene: DeskScene): Promise<string> {
  const { cast, desk, walkin, service_id } = scene;
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: aFutureDay(),
    time: '09:30',
    capacity: 1,
  });
  const booked = await book(desk, { studio_id: cast.studio_id, session_id, person_id: walkin });
  expect(at(booked, ['state'])).toBe('booked');
  const passes = await desk.get('/api/v1/people/passes', { person_id: walkin });
  expect(numberAt(passes, 'items', 0, 'left')).toBe(9);
  return session_id;
}

async function waitlistThenCancel(scene: DeskScene, session_id: string): Promise<void> {
  const { cast, desk, walkin, second } = scene;
  const first = await desk.get('/api/v1/people/bookings', { person_id: walkin });
  const booking_id = textAt(first, 'coming', 0, 'booking_id');
  const waiting = await book(desk, {
    studio_id: cast.studio_id,
    session_id,
    person_id: second,
    when_full: 'wait',
  });
  expect(at(waiting, ['state'])).toBe('waitlisted');
  const cancelled = await desk.post('/api/v1/desk/cancel', {
    studio_id: cast.studio_id,
    booking_id,
  });
  cast.mails.expect('wren.waiting@example.com', 'You have a place now');
  expect(at(cancelled, ['state'])).toBe('cancelled');
  expect(at(cancelled, ['visit_returned'])).toBe(true);
  expect(at(cancelled, ['fee'])).toBeNull();
  const firstPasses = await desk.get('/api/v1/people/passes', { person_id: walkin });
  expect(numberAt(firstPasses, 'items', 0, 'left')).toBe(10);
  const secondBookings = await desk.get('/api/v1/people/bookings', { person_id: second });
  expect(at(secondBookings, ['coming', 0, 'state'])).toBe('booked');
  const roster = await desk.get('/api/v1/desk/roster', {
    studio_id: cast.studio_id,
    session_id,
  });
  expect(listAt(roster, 'items')).toHaveLength(1);
  expect(at(roster, ['items', 0, 'person_id'])).toBe(second);
  expect(at(roster, ['items', 0, 'state'])).toBe('booked');
}

async function checkInToday(scene: DeskScene): Promise<void> {
  const { cast, desk, second, service_id } = scene;
  const starts = soon();
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: localDay(starts),
    time: localTime(starts),
    capacity: 5,
  });
  const booked = await book(desk, { studio_id: cast.studio_id, session_id, person_id: second });
  expect(at(booked, ['state'])).toBe('booked');
  await desk.post('/api/v1/desk/check-in', {
    studio_id: cast.studio_id,
    booking_id: textAt(booked, 'booking_id'),
  });
  const roster = await desk.get('/api/v1/desk/roster', {
    studio_id: cast.studio_id,
    session_id,
  });
  expect(at(roster, ['check_in_open'])).toBe(true);
  expect(at(roster, ['items', 0, 'state'])).toBe('attended');
}

async function countCash(scene: DeskScene, before: number): Promise<void> {
  const { cast, desk } = scene;
  const expected = await cashExpected(desk, cast.studio_id);
  expect(expected).toBe(before + 15_000);
  const counted = await desk.post('/api/v1/money/cash/count', {
    studio_id: cast.studio_id,
    expected,
    counted: expected,
    banked: 10_000,
  });
  expect(numberAt(counted, 'expected')).toBe(before + 5_000);
  expect(numberAt(counted, 'items', 0, 'expected')).toBe(expected);
  expect(numberAt(counted, 'items', 0, 'counted')).toBe(expected);
  expect(numberAt(counted, 'items', 0, 'banked')).toBe(10_000);
}

const NOTE = { audience: 'all_staff', pinned: false };

async function healthNoteIsHidden(scene: DeskScene): Promise<void> {
  const { cast, desk, walkin } = scene;
  const about = { studio_id: cast.studio_id, person_id: walkin };
  const write = async (text: string, sensitive: boolean): Promise<unknown> =>
    cast.owner.post('/api/v1/people/notes/write', {
      ...about,
      content: { ...NOTE, text, sensitive },
    });
  await write('Likes a place near the door', false);
  await write('Has a weak knee', true);
  expect(listAt(await cast.owner.get('/api/v1/people/notes', about), 'items')).toHaveLength(2);
  const seen = await desk.get('/api/v1/people/notes', about);
  expect(listAt(seen, 'items')).toHaveLength(1);
  expect(at(seen, ['items', 0, 'content', 'text'])).toBe('Likes a place near the door');
  expect(at(seen, ['some_hidden'])).toBe(true);
}

async function refusals(scene: DeskScene, order: Sale): Promise<void> {
  const { cast, desk, walkin, service_id } = scene;
  const day = aFutureDay();
  const refund = await desk.refused('/api/v1/money/refund', {
    order_id: order.order,
    order_line_id: order.line,
    payment_id: order.payment,
    amount: 1_000,
    back_to: 'cash',
    after: 'keeps',
    reason: 'Not allowed',
  });
  expect(refund).toBe('not_allowed');
  const statement = await desk.refused(
    withQuery('/api/v1/money/statement', { from: day, until: day }),
  );
  expect(statement).toBe('not_allowed');
  const pass = await desk.refused('/api/v1/passes/give', {
    person_id: walkin,
    product_id: cast.product_id,
  });
  expect(pass).toBe('not_allowed');
  const schedule = await desk.refused('/api/v1/sessions/create', {
    studio_id: cast.studio_id,
    service_id,
    day,
    plan: plan('14:00', 8),
  });
  expect(schedule).toBe('not_allowed');
  expect(await desk.refused('/api/v1/team')).toBe('not_allowed');
  expect(await desk.refused('/api/v1/marketing/plans')).toBe('not_allowed');
}

export function deskJourney(cast: () => Cast): void {
  it('Desk runs a day', async () => {
    const scene = await openDesk(cast());
    const before = await cashExpected(scene.desk, scene.cast.studio_id);
    await notePaper(scene);
    const order = await sellPack(scene);
    const session_id = await firstBooked(scene);
    await waitlistThenCancel(scene, session_id);
    await checkInToday(scene);
    await countCash(scene, before);
    await healthNoteIsHidden(scene);
    await refusals(scene, order);
  });
}
