import { expect, it } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import { type Bought, buyPack } from './buying.ts';
import {
  aFutureDay,
  book,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  localDay,
  makeClient,
  makeService,
  type Person,
  withQuery,
} from './cast.ts';

interface ManagerScene {
  readonly cast: Cast;
  readonly manager: Person;
  readonly first: string;
  readonly second: string;
  readonly session_id: string;
}

async function openManager(cast: Cast): Promise<ManagerScene> {
  const manager = await cast.hires('Mona', 'manager');
  const first = await makeClient(manager, 'Nora', 'nora.manager@example.com');
  const second = await makeClient(manager, 'Ned', 'ned.manager@example.com');
  for (const person_id of [first, second]) {
    await cast.owner.post('/api/v1/passes/give', { person_id, product_id: cast.product_id });
  }
  const service_id = await makeService(cast.owner, { name: 'Manager flow' });
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: aFutureDay(),
    time: '17:00',
    capacity: 2,
  });
  for (const person_id of [first, second]) {
    const booked = await book(manager, { studio_id: cast.studio_id, session_id, person_id });
    expect(at(booked, ['state'])).toBe('booked');
  }
  return { cast, manager, first, second, session_id };
}

async function passCount(manager: Person, person_id: string): Promise<number> {
  const passes = await manager.get('/api/v1/people/passes', { person_id });
  return numberAt(passes, 'items', 0, 'left');
}

async function cancelClass(scene: ManagerScene): Promise<void> {
  const { cast, manager, first, second, session_id } = scene;
  scene.cast.mails.expect('nora.manager@example.com', 'Cancelled by the studio');
  scene.cast.mails.expect('ned.manager@example.com', 'Cancelled by the studio');
  await manager.post('/api/v1/sessions/cancel', {
    studio_id: cast.studio_id,
    session_id,
    reason: 'The instructor is ill',
  });
  for (const person_id of [first, second]) {
    const bookings = await manager.get('/api/v1/people/bookings', { person_id });
    expect(at(bookings, ['coming', 0, 'state'])).toBe('cancelled');
    expect(at(bookings, ['coming', 0, 'session_cancelled'])).toBe(true);
    expect(await passCount(manager, person_id)).toBe(10);
  }
}

// Until the next day, because midnight may pass between the two readings.
function statementPathRange(day: string): string {
  return withQuery('/api/v1/money/statement', { from: day, until: dayPlus(day, 1) });
}

function standingAmount(statement: unknown, account: string): number {
  const found = listAt(statement, 'standing').find((one) => textAt(one, 'account') === account);
  return numberAt(found, 'amount');
}

async function refundState(manager: Person, order_id: string): Promise<string> {
  const read = await manager.get('/api/v1/desk/sale', { order_id });
  return textAt(read, 'refunds', 0, 'state');
}

async function refundPartly(scene: ManagerScene, bought: Bought): Promise<void> {
  const { manager } = scene;
  const day = localDay();
  const before = await manager.get(statementPathRange(day));
  const beforeIncome = numberAt(before, 'income');
  const beforeCosts = numberAt(before, 'costs');
  const beforeResult = numberAt(before, 'result');
  const beforeDeferred = standingAmount(before, 'deferred_revenue');
  const beforeClearing = standingAmount(before, 'provider_clearing');
  const wanted = {
    order_id: bought.order_id,
    order_line_id: bought.line_id,
    payment_id: bought.payment_id,
    amount: 4_000,
    back_to: 'original',
    after: 'keeps',
    reason: 'A visit was not needed',
  };
  expect(await manager.refused('/api/v1/money/refund', wanted)).toBe('needs_strong_sign_in');
  await manager.strong();
  const refunded = await manager.post('/api/v1/money/refund', wanted);
  expect(at(refunded, ['order', 'state'])).toBe('part_refunded');
  expect(numberAt(refunded, 'order', 'total')).toBe(15_000);
  expect(at(refunded, ['order', 'lines', 0, 'refunded'])).toBe(4_000);
  expect(at(refunded, ['order', 'refunds', 0, 'amount'])).toBe(4_000);
  const state = (): Promise<string> => refundState(manager, bought.order_id);
  await expect.poll(state, { timeout: 30_000, interval: 100 }).toBe('succeeded');
  const order = await manager.get('/api/v1/desk/sale', { order_id: bought.order_id });
  expect(at(order, ['state'])).toBe('part_refunded');
  expect(numberAt(order, 'total')).toBe(15_000);
  expect(at(order, ['lines', 0, 'refunded'])).toBe(4_000);
  expect(at(order, ['refunds', 0, 'state'])).toBe('succeeded');
  const after = await manager.get(statementPathRange(day));
  expect(numberAt(after, 'income')).toBe(beforeIncome);
  expect(numberAt(after, 'costs')).toBe(beforeCosts);
  expect(numberAt(after, 'result')).toBe(beforeResult);
  expect(standingAmount(after, 'deferred_revenue')).toBe(beforeDeferred - 4_000);
  expect(standingAmount(after, 'provider_clearing')).toBe(beforeClearing - 4_000);
}

async function managerRefusals(scene: ManagerScene): Promise<void> {
  const { cast, manager } = scene;
  expect(await manager.refused('/api/v1/team')).toBe('not_allowed');
  expect(await manager.refused('/api/v1/card-accounts')).toBe('not_allowed');
  const release = await manager.refused('/api/v1/pay/release', {
    studio_id: cast.studio_id,
    day: localDay(),
    people: [{ person_id: manager.person_id, total: 0, to_pay: 0 }],
  });
  expect(release).toBe('not_allowed');
  expect(await manager.refused('/api/v1/upkeep/backups')).toBe('not_allowed');
}

export function managerJourney(cast: () => Cast): void {
  it('Manager calls a class off and gives money back', async () => {
    const scene = await openManager(cast());
    await cancelClass(scene);
    await makeClient(scene.manager, 'Cara', 'cara.manager@example.com');
    const buyer = await scene.cast.client('cara.manager@example.com');
    const bought = await buyPack(scene.cast, buyer);
    await refundPartly(scene, bought);
    await managerRefusals(scene);
  });
}
