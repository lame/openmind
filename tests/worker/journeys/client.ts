import { expect, it } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import { buyPack } from './buying.ts';
import {
  aFutureDay,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  localDay,
  makeClient,
  makeService,
  type Person,
  publishWaiver,
  readAnswer,
  type Waiver,
  withQuery,
} from './cast.ts';

const VISITOR_IP = '192.0.2.251';

interface OnlineSetup {
  readonly day: string;
  readonly session_id: string;
  readonly waiver: Waiver;
}

interface OnlineScene extends OnlineSetup {
  readonly cast: Cast;
  readonly clio: Person;
  readonly email: string;
}

interface PrivateScene {
  readonly cast: Cast;
  readonly client: Person;
  readonly option_id: string;
  readonly day: string;
}

async function namedClient(
  cast: Cast,
  email: string,
  given: string,
  family: string,
): Promise<Person> {
  const person = await cast.client(email);
  await person.post('/api/v1/me/update', { given_name: given, family_name: family });
  const me = await person.get('/api/v1/me');
  expect(at(me, ['given_name'])).toBe(given);
  return person;
}

async function openOnline(cast: Cast): Promise<OnlineSetup> {
  const service_id = await makeService(cast.owner, { name: 'Client flow' });
  const waiver = await publishWaiver(cast, service_id, 'Client waiver');
  const day = aFutureDay();
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day,
    time: '09:30',
    capacity: 5,
  });
  return { day, session_id, waiver };
}

async function visitorReads(cast: Cast, day: string, session_id: string): Promise<void> {
  const path = withQuery('/api/v1/schedule', { studio_id: cast.studio_id, from: day, to: day });
  const response = await cast.raw(path, { headers: { 'CF-Connecting-IP': VISITOR_IP } });
  const answer = await readAnswer(response, 'public schedule');
  const found = listAt(answer, 'items').find((one) => textAt(one, 'session_id') === session_id);
  expect(at(found, ['places_left'])).toBe(5);
}

async function visitorCannotBook(cast: Cast, session_id: string): Promise<void> {
  const response = await cast.raw('/api/v1/bookings/create', {
    method: 'POST',
    headers: {
      'CF-Connecting-IP': VISITOR_IP,
      Origin: cast.origin,
      'Idempotency-Key': 'journey-visitor-1',
    },
    body: JSON.stringify({ session_id }),
  });
  expect(response.status).toBe(401);
  expect(textAt(await response.json(), 'code')).toBe('needs_sign_in');
}

async function signInClient(cast: Cast, email: string): Promise<Person> {
  const person = await cast.client(email);
  expect(person.needs_name).toBe(true);
  const fresh = await person.get('/api/v1/me');
  expect(at(fresh, ['roles'])).toEqual([]);
  expect(at(fresh, ['permissions'])).toEqual([]);
  await person.post('/api/v1/me/update', { given_name: 'Clio', family_name: 'Client' });
  const named = await person.get('/api/v1/me');
  expect(at(named, ['given_name'])).toBe('Clio');
  return person;
}

async function passLeft(person: Person, person_id?: string): Promise<number> {
  const query = person_id === undefined ? undefined : { person_id };
  const passes = await person.get('/api/v1/me/passes', query);
  return numberAt(passes, 'items', 0, 'left');
}

async function bookWithPass(scene: OnlineScene): Promise<string> {
  const booked = await scene.clio.post('/api/v1/bookings/create', {
    session_id: scene.session_id,
  });
  expect(at(booked, ['state'])).toBe('booked');
  const mine = await scene.clio.get('/api/v1/me/bookings');
  expect(at(mine, ['coming', 0, 'state'])).toBe('booked');
  expect(at(mine, ['coming', 0, 'payment'])).toBe('pass');
  expect(await passLeft(scene.clio)).toBe(9);
  return textAt(booked, 'booking_id');
}

async function signWaiver(scene: OnlineScene): Promise<void> {
  const forms = await scene.clio.get('/api/v1/me/forms');
  expect(listAt(forms, 'to_sign')).toHaveLength(1);
  expect(at(forms, ['to_sign', 0, 'form_id'])).toBe(scene.waiver.form_id);
  expect(at(forms, ['to_sign', 0, 'edition'])).toBe(scene.waiver.edition);
  await scene.clio.post('/api/v1/me/forms/sign', {
    form_id: scene.waiver.form_id,
    edition: scene.waiver.edition,
    signed_name: 'Clio Client',
  });
  const after = await scene.clio.get('/api/v1/me/forms');
  expect(listAt(after, 'to_sign')).toEqual([]);
  expect(at(after, ['signed', 0, 'counts'])).toBe(true);
  expect(at(after, ['signed', 0, 'on_paper'])).toBe(false);
}

async function cancelInTime(scene: OnlineScene, booking_id: string): Promise<void> {
  const cancelled = await scene.clio.post('/api/v1/bookings/cancel', { booking_id });
  expect(at(cancelled, ['state'])).toBe('cancelled');
  expect(at(cancelled, ['visit_returned'])).toBe(true);
  expect(at(cancelled, ['fee'])).toBeNull();
  expect(await passLeft(scene.clio)).toBe(10);
  const mine = await scene.clio.get('/api/v1/me/bookings');
  expect(listAt(mine, 'coming')).toEqual([]);
}

async function onlineRefusals(scene: OnlineScene, booking_id: string): Promise<void> {
  const { cast, clio, day, session_id } = scene;
  const other = await cast.client('other.client@example.com');
  expect(await other.refused('/api/v1/bookings/cancel', { booking_id })).toBe('not_found');
  const passes = await clio.refused(withQuery('/api/v1/me/passes', { person_id: other.person_id }));
  expect(passes).toBe('not_found');
  const roster = await clio.refused(
    withQuery('/api/v1/desk/roster', { studio_id: cast.studio_id, session_id }),
  );
  expect(roster).toBe('not_allowed');
  expect(await clio.refused('/api/v1/people')).toBe('not_allowed');
  const office = await clio.refused(
    withQuery('/api/v1/schedule/office', { studio_id: cast.studio_id, from: day, to: day }),
  );
  expect(office).toBe('not_allowed');
  expect(
    await clio.refused('/api/v1/bookings/create', { session_id, person_id: other.person_id }),
  ).toBe('not_found');
}

const DAYS = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];

async function setHours(cast: Cast): Promise<void> {
  const owner = cast.owner;
  const query = { studio_id: cast.studio_id, person_id: owner.person_id };
  const told = await owner.get('/api/v1/appointments/hours', query);
  const hours = DAYS.map((weekday) => ({
    on: { type: 'every', weekday },
    from: '09:00',
    until: '17:00',
    open: true,
  }));
  await owner.post('/api/v1/appointments/hours/set', {
    studio_id: cast.studio_id,
    person_id: owner.person_id,
    version: numberAt(told, 'hours_version'),
    hours,
  });
}

async function openPrivate(cast: Cast): Promise<PrivateScene> {
  const client = await namedClient(cast, 'pia.private@example.com', 'Pia', 'Private');
  const service_id = await makeService(cast.owner, {
    name: 'Private hour',
    kind: 'appointment',
    capacity: 1,
  });
  const product = await cast.owner.post('/api/v1/products/create', {
    terms: { type: 'drop_in', valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Private hour' } },
    on_sale: true,
    coverage: [{ service_id }],
    price: 9_000,
  });
  const product_id = textAt(product, 'product_id');
  const made = await cast.owner.post('/api/v1/appointments/options/create', {
    option: {
      service_id,
      product_id,
      copy: { en: { name: '60 minutes' } },
      minutes: 60,
      people_max: 1,
      held_at: 'studio',
      way: 'at_once',
      paid: 'after',
      uses: 1,
      staff: [{ person_id: cast.owner.person_id }],
    },
  });
  await setHours(cast);
  await cast.owner.post('/api/v1/passes/give', {
    person_id: client.person_id,
    product_id,
  });
  return {
    cast,
    client,
    option_id: textAt(made, 'appointment_option_id'),
    day: dayPlus(localDay(), 3),
  };
}

async function privateTimes(scene: PrivateScene): Promise<string[]> {
  const times = await scene.client.get('/api/v1/appointments/times', {
    studio_id: scene.cast.studio_id,
    appointment_option_id: scene.option_id,
    from: scene.day,
    to: scene.day,
  });
  const slots = listAt(times, 'items').map((one) => textAt(one, 'when', 'starts_at'));
  expect(slots.length).toBeGreaterThan(1);
  return slots;
}

async function bookPrivate(scene: PrivateScene, first: string): Promise<string> {
  const booked = await scene.client.post('/api/v1/appointments/book', {
    studio_id: scene.cast.studio_id,
    appointment_option_id: scene.option_id,
    starts_at: first,
  });
  expect(at(booked, ['state'])).toBe('booked');
  const mine = await scene.client.get('/api/v1/me/bookings');
  expect(at(mine, ['coming', 0, 'state'])).toBe('booked');
  expect(at(mine, ['coming', 0, 'when', 'starts_at'])).toBe(first);
  expect(at(mine, ['coming', 0, 'can_move'])).toBe(true);
  expect(await passLeft(scene.client)).toBe(0);
  return textAt(booked, 'booking_id');
}

async function movePrivate(scene: PrivateScene, booking_id: string, last: string): Promise<void> {
  await scene.client.post('/api/v1/appointments/move', { booking_id, starts_at: last });
  const mine = await scene.client.get('/api/v1/me/bookings');
  const found = listAt(mine, 'coming').find((one) => textAt(one, 'booking_id') === booking_id);
  expect(at(found, ['state'])).toBe('booked');
  expect(at(found, ['when', 'starts_at'])).toBe(last);
  expect(await passLeft(scene.client)).toBe(0);
}

async function linkChild(desk: Person, parent: Person, child: string): Promise<void> {
  await desk.post('/api/v1/people/guardians/set', {
    guardian_id: parent.person_id,
    dependent_id: child,
    can_book: true,
    can_pay: true,
  });
  const family = await parent.get('/api/v1/me/family');
  const found = listAt(family, 'items').find((one) => textAt(one, 'person_id') === child);
  expect(at(found, ['can_book'])).toBe(true);
  expect(at(found, ['can_pay'])).toBe(true);
}

async function familyClass(cast: Cast): Promise<string> {
  const service_id = await makeService(cast.owner, { name: 'Family flow' });
  return classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: aFutureDay(),
    time: '10:30',
    capacity: 5,
  });
}

export function clientJourney(cast: () => Cast): void {
  it('New client books and pays online', async () => {
    const c = cast();
    const setup = await openOnline(c);
    await visitorReads(c, setup.day, setup.session_id);
    await visitorCannotBook(c, setup.session_id);
    const email = 'clio.client@example.com';
    const clio = await signInClient(c, email);
    const scene: OnlineScene = { ...setup, cast: c, clio, email };
    const bought = await buyPack(c, clio, true);
    expect(bought.line_id).toMatch(/^oln_/);
    const first = await bookWithPass(scene);
    await signWaiver(scene);
    await cancelInTime(scene, first);
    c.mails.expect(email, 'You are booked');
    const again = await bookWithPass(scene);
    await onlineRefusals(scene, again);
  });
  it('Client takes a private hour', async () => {
    const scene = await openPrivate(cast());
    const slots = await privateTimes(scene);
    const first = slots[0];
    const last = slots[slots.length - 1];
    if (first === undefined || last === undefined) {
      throw new Error('no private times were offered');
    }
    const booking_id = await bookPrivate(scene, first);
    await movePrivate(scene, booking_id, last);
  });
  it('Parent books for a child', async () => {
    const c = cast();
    const desk = await c.hires('Faye', 'front_desk');
    const parent = await namedClient(c, 'pat.parent@example.com', 'Pat', 'Parent');
    const child = await makeClient(desk, 'Kim');
    const other = await makeClient(desk, 'Lee');
    await linkChild(desk, parent, child);
    const session_id = await familyClass(c);
    await c.owner.post('/api/v1/passes/give', { person_id: child, product_id: c.product_id });
    const booked = await parent.post('/api/v1/bookings/create', {
      session_id,
      person_id: child,
    });
    expect(at(booked, ['state'])).toBe('booked');
    const mine = await parent.get('/api/v1/me/bookings', { person_id: child });
    expect(at(mine, ['coming', 0, 'state'])).toBe('booked');
    expect(await passLeft(parent, child)).toBe(9);
    expect(await parent.refused('/api/v1/bookings/create', { session_id, person_id: other })).toBe(
      'not_found',
    );
  });
}
