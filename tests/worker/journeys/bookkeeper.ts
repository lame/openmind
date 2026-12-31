import { expect, it } from 'vitest';
import { at, numberAt, textAt } from '../studio.ts';
import {
  type Cast,
  dayPlus,
  lastMonday,
  listAt,
  localDay,
  type Person,
  withQuery,
} from './cast.ts';

interface PayScene {
  readonly cast: Cast;
  readonly bookkeeper: Person;
  readonly instructor: Person;
  readonly other: Person;
  readonly manager: Person;
  readonly monday: string;
  readonly today: string;
}

function statementPath(from: string, until: string): string {
  return withQuery('/api/v1/money/statement', { from, until });
}

function lineAmount(statement: unknown, account: string): number {
  const found = listAt(statement, 'earned').find((one) => textAt(one, 'account') === account);
  return found === undefined ? 0 : numberAt(found, 'amount');
}

async function openPay(cast: Cast): Promise<PayScene> {
  const bookkeeper = await cast.hires('Bella', 'bookkeeper');
  const instructor = await cast.hires('Ira', 'instructor');
  const other = await cast.hires('Olga', 'instructor');
  const manager = await cast.hires('Milo', 'manager');
  const today = localDay();
  const monday = lastMonday(today);
  await manager.post('/api/v1/time-cards/pay-period', {
    studio_id: cast.studio_id,
    period: { first_monday: monday, weeks: 1 },
  });
  await bookkeeper.strong();
  const agreed = await bookkeeper.post('/api/v1/pay/terms/agree', {
    studio_id: cast.studio_id,
    person_id: instructor.person_id,
    from: dayPlus(monday, -28),
    terms: { type: 'hourly', rate: 4_500 },
  });
  expect(textAt(agreed, 'agreement_id')).toMatch(/^agr_/);
  const terms = await bookkeeper.get('/api/v1/pay/terms', { studio_id: cast.studio_id });
  const mine = listAt(terms, 'items').find(
    (one) => textAt(one, 'person_id') === instructor.person_id,
  );
  expect(at(mine, ['agreed', 0, 'terms'])).toEqual({ type: 'hourly', rate: 4_500 });
  return { cast, bookkeeper, instructor, other, manager, monday, today };
}

async function writeAndApprove(scene: PayScene): Promise<void> {
  const { cast, instructor, manager, monday, today } = scene;
  const saved = await instructor.post('/api/v1/time-cards/lines/save', {
    studio_id: cast.studio_id,
    person_id: instructor.person_id,
    plan: { day: monday, minutes: 120, note: 'Taught the extra workshop' },
  });
  expect(textAt(saved, 'time_line_id')).toMatch(/^tim_/);
  const query = { studio_id: cast.studio_id, day: monday };
  const card = await instructor.get('/api/v1/time-cards/one', query);
  expect(at(card, ['week', 'state'])).toBe('open');
  expect(numberAt(card, 'lines', 0, 'plan', 'minutes')).toBe(120);
  const sent = await instructor.post('/api/v1/time-cards/send', {
    studio_id: cast.studio_id,
    person_id: instructor.person_id,
    monday,
    version: numberAt(card, 'week', 'version'),
  });
  expect(sent).toEqual({});
  const sentCard = await instructor.get('/api/v1/time-cards/one', query);
  expect(at(sentCard, ['week', 'state'])).toBe('sent');
  const managerCard = await manager.get('/api/v1/time-cards/one', {
    studio_id: cast.studio_id,
    person_id: instructor.person_id,
    day: monday,
  });
  expect(at(managerCard, ['week', 'state'])).toBe('sent');
  await manager.post('/api/v1/time-cards/approve', {
    studio_id: cast.studio_id,
    person_id: instructor.person_id,
    monday,
    version: numberAt(managerCard, 'week', 'version'),
  });
  const approved = await instructor.get('/api/v1/time-cards/one', query);
  expect(at(approved, ['week', 'state'])).toBe('approved');
  expect(at(approved, ['today'])).toBe(today);
}

async function payOne(scene: PayScene): Promise<string> {
  const { cast, bookkeeper, instructor, monday } = scene;
  const list = await bookkeeper.get('/api/v1/pay', {
    studio_id: cast.studio_id,
    day: monday,
  });
  const mine = listAt(list, 'items').find(
    (one) => textAt(one, 'person_id') === instructor.person_id,
  );
  expect(at(mine, ['state'])).toBe('ready');
  expect(at(mine, ['gaps'])).toEqual([]);
  expect(numberAt(mine, 'total')).toBe(9_000);
  expect(numberAt(mine, 'to_pay')).toBe(9_000);
  await bookkeeper.strong();
  await bookkeeper.post('/api/v1/pay/release', {
    studio_id: cast.studio_id,
    day: monday,
    people: [{ person_id: instructor.person_id, total: 9_000, to_pay: 9_000 }],
  });
  const released = await bookkeeper.get('/api/v1/pay', {
    studio_id: cast.studio_id,
    day: monday,
  });
  const one = listAt(released, 'items').find(
    (item) => textAt(item, 'person_id') === instructor.person_id,
  );
  expect(at(one, ['state'])).toBe('released');
  expect(at(one, ['paid'])).toBeNull();
  const statement_id = textAt(one, 'statement_id');
  await bookkeeper.strong();
  await bookkeeper.post('/api/v1/pay/mark-paid', {
    studio_id: cast.studio_id,
    statement_ids: [statement_id],
    paid: { on: scene.today, how: 'bank' },
  });
  const paid = await bookkeeper.get('/api/v1/pay', {
    studio_id: cast.studio_id,
    day: monday,
  });
  const paidOne = listAt(paid, 'items').find(
    (item) => textAt(item, 'person_id') === instructor.person_id,
  );
  expect(at(paidOne, ['state'])).toBe('paid');
  expect(at(paidOne, ['paid'])).toEqual({ on: scene.today, how: 'bank' });
  expect(numberAt(paidOne, 'total')).toBe(9_000);
  return statement_id;
}

async function ownStatements(scene: PayScene, statement_id: string): Promise<void> {
  const { instructor, other, monday, today } = scene;
  const mine = await instructor.get('/api/v1/me/pay');
  expect(listAt(mine, 'items')).toHaveLength(1);
  expect(at(mine, ['items', 0, 'statement_id'])).toBe(statement_id);
  expect(at(mine, ['items', 0, 'total'])).toBe(9_000);
  expect(at(mine, ['items', 0, 'from'])).toBe(monday);
  expect(at(mine, ['items', 0, 'until'])).toBe(dayPlus(monday, 6));
  expect(at(mine, ['items', 0, 'paid'])).toEqual({ on: today, how: 'bank' });
  expect(at(mine, ['items', 0, 'lines', 0, 'amount'])).toBe(9_000);
  expect(at(mine, ['items', 0, 'lines', 0, 'basis', 'type'])).toBe('hours');
  const theirs = await other.get('/api/v1/me/pay');
  expect(listAt(theirs, 'items')).toEqual([]);
}

async function costs(scene: PayScene, before: unknown): Promise<void> {
  const { bookkeeper, today } = scene;
  const added = await bookkeeper.post('/api/v1/money/expenses/add', {
    day: today,
    kind: 'supplies',
    payee: 'Yoga Mats Supply',
    amount: 12_345,
    from: 'bank',
  });
  expect(textAt(added, 'counts_on')).toBe(today);
  const after = await bookkeeper.get(statementPath(scene.monday, today));
  expect(numberAt(after, 'costs')).toBe(numberAt(before, 'costs') + 21_345);
  const payrollBefore = lineAmount(before, 'instructor_cost');
  expect(lineAmount(after, 'instructor_cost')).toBe(payrollBefore + 9_000);
  const expenseBefore = lineAmount(before, 'other_expense');
  expect(lineAmount(after, 'other_expense')).toBe(expenseBefore + 12_345);
  const list = await bookkeeper.get('/api/v1/money/expenses', {
    from: scene.monday,
    until: today,
  });
  const found = listAt(list, 'items').find(
    (one) => textAt(one, 'expense_id') === textAt(added, 'expense_id'),
  );
  expect(at(found, ['amount'])).toBe(12_345);
}

async function payRefusals(scene: PayScene): Promise<void> {
  const { cast, bookkeeper, instructor, monday } = scene;
  expect(await bookkeeper.refused('/api/v1/people')).toBe('not_allowed');
  const booked = await bookkeeper.refused('/api/v1/desk/book', {
    studio_id: cast.studio_id,
    session_id: 'ses_00000000010000000000000000',
    person_id: instructor.person_id,
  });
  expect(booked).toBe('not_allowed');
  const office = await bookkeeper.refused(
    withQuery('/api/v1/schedule/office', {
      studio_id: cast.studio_id,
      from: scene.today,
      to: scene.today,
    }),
  );
  expect(office).toBe('not_allowed');
  const role = await bookkeeper.refused('/api/v1/team/give-role', {
    person_id: instructor.person_id,
    role: { type: 'named', role: 'front_desk' },
    studio_id: cast.studio_id,
  });
  expect(role).toBe('not_allowed');
  const front = await cast.hires('Fran', 'front_desk');
  const pay = await front.refused(
    withQuery('/api/v1/pay', { studio_id: cast.studio_id, day: monday }),
  );
  expect(pay).toBe('not_allowed');
}

export function bookkeeperJourney(cast: () => Cast): void {
  it('Month end', async () => {
    const scene = await openPay(cast());
    await writeAndApprove(scene);
    const before = await scene.bookkeeper.get(statementPath(scene.monday, scene.today));
    const statement_id = await payOne(scene);
    await ownStatements(scene, statement_id);
    await costs(scene, before);
    await payRefusals(scene);
  }, 30_000);
}
