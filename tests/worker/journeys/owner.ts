import { expect, it } from 'vitest';
import { at, textAt } from '../studio.ts';
import {
  aFutureDay,
  type Cast,
  classOn,
  listAt,
  makeClient,
  type Person,
  plan,
  withQuery,
} from './cast.ts';

function findStudio(places: unknown, studio_id: string): unknown {
  const found = listAt(places, 'items').find(
    (item) => textAt(item, 'studio', 'studio_id') === studio_id,
  );
  if (found === undefined) {
    throw new Error(`studio ${studio_id} is not listed`);
  }
  return found;
}

async function seesItLive(cast: Cast): Promise<void> {
  const owner = cast.owner;
  await owner.strong();
  const company = await owner.get('/api/v1/company');
  expect(at(company, ['merchants', 0, 'state'])).toBe('live');
  const merchant_id = textAt(company, 'merchants', 0, 'merchant_id');
  const places = await owner.get('/api/v1/places');
  expect(at(findStudio(places, cast.studio_id), ['state'])).toBe('open');
  const listed = await owner.get('/api/v1/card-accounts');
  expect(at(listed, ['items', 0, 'account', 'money'])).toBe('test');
  const refused = await owner.refused('/api/v1/card-accounts/connect', {
    merchant_id,
    secret_key: 'rk_test_madeupkey',
    public_key: 'pk_test_madeupkey',
  });
  expect(refused).toBe('not_in_try_out');
}

async function secondStudio(cast: Cast): Promise<string> {
  const owner = cast.owner;
  await owner.strong();
  const made = await owner.post('/api/v1/studios/create', {
    language: 'en',
    name: 'Harbour Yoga North',
    style: 'both',
    time_zone: 'America/New_York',
  });
  const studio_id = textAt(made, 'studio_id');
  await owner.post('/api/v1/studios/open', { studio_id });
  const studios = await owner.get('/api/v1/studios');
  const names = listAt(studios, 'items').map((one) => textAt(one, 'name'));
  expect(names).toContain('Harbour Yoga North');
  const places = await owner.get('/api/v1/places');
  expect(at(findStudio(places, studio_id), ['state'])).toBe('open');
  return studio_id;
}

async function teamRoleGrant(
  cast: Cast,
  target: { readonly person_id: string; readonly role: string },
): Promise<string> {
  const team = await cast.owner.get('/api/v1/team');
  const member = listAt(team, 'items').find((one) => textAt(one, 'person_id') === target.person_id);
  if (member === undefined) {
    throw new Error(`person ${target.person_id} is not on the team`);
  }
  for (const role of listAt(member, 'roles')) {
    if (at(role, ['held', 'role', 'role']) === target.role) {
      return textAt(role, 'role_grant_id');
    }
  }
  throw new Error(`person ${target.person_id} holds no ${target.role} role`);
}

async function hirePair(cast: Cast, second: string): Promise<{ admin: Person; manager: Person }> {
  const admin = await cast.hires('Ada', 'admin');
  const manager = await cast.hires('Mia', 'manager', second);
  const code = await cast.owner.refused('/api/v1/team/give-role', {
    person_id: manager.person_id,
    role: { type: 'named', role: 'admin' },
    studio_id: second,
  });
  expect(code).toBe('wrong_fields');
  return { admin, manager };
}

async function managerPlans(cast: Cast, second: string, manager: Person): Promise<void> {
  const day = aFutureDay();
  const there = await classOn(manager, {
    studio_id: second,
    service_id: cast.service_id,
    day,
    time: '10:00',
    capacity: 8,
  });
  const office = await manager.get('/api/v1/schedule/office', {
    studio_id: second,
    from: day,
    to: day,
  });
  const ids = listAt(office, 'items').map((one) => textAt(one, 'session_id'));
  expect(ids).toContain(there);
  const code = await manager.refused('/api/v1/sessions/create', {
    studio_id: cast.studio_id,
    service_id: cast.service_id,
    day,
    plan: plan('11:00', 8),
  });
  expect(code).toBe('not_allowed');
}

async function rolesStayAtTheirStudio(cast: Cast, second: string): Promise<void> {
  const desk = await cast.hires('Dora', 'front_desk', cast.studio_id);
  const cash = '/api/v1/money/cash';
  expect(at(await desk.get(cash, { studio_id: cast.studio_id }), ['expected'])).toBeTypeOf(
    'number',
  );
  expect(await desk.refused(withQuery(cash, { studio_id: second }))).toBe('not_allowed');
  const sale = await desk.refused('/api/v1/desk/sale/start', {
    studio_id: second,
    buyer_id: await makeClient(desk, 'Sol'),
    lines: [{ product_id: cast.product_id }],
  });
  expect(sale).toBe('not_allowed');
  const bookkeeper = await cast.hires('Boris', 'bookkeeper', second);
  const terms = '/api/v1/pay/terms';
  // It throws when it is refused.
  await bookkeeper.get(terms, { studio_id: second });
  const other = withQuery(terms, { studio_id: cast.studio_id });
  expect(await bookkeeper.refused(other)).toBe('not_allowed');
}

async function adminGives(cast: Cast, admin: Person, ownerGrant: string): Promise<void> {
  await admin.strong();
  const person_id = await makeClient(admin, 'Desk', 'desk.helper@example.com');
  const given = await admin.post('/api/v1/team/give-role', {
    person_id,
    role: { type: 'named', role: 'front_desk' },
    studio_id: cast.studio_id,
    email: 'desk.helper@example.com',
  });
  expect(textAt(given, 'role_grant_id')).toMatch(/^rol_/);
  const team = await admin.get('/api/v1/team');
  const listed = listAt(team, 'items').map((one) => textAt(one, 'person_id'));
  expect(listed).toContain(person_id);
  const makeOwner = await admin.refused('/api/v1/team/give-role', {
    person_id,
    role: { type: 'named', role: 'owner' },
  });
  expect(makeOwner).toBe('not_allowed');
  const take = await admin.refused('/api/v1/team/take-role', {
    role_grant_id: ownerGrant,
  });
  expect(take).toBe('not_allowed');
}

async function ownerKeepsLast(cast: Cast): Promise<string> {
  await cast.owner.strong();
  const owner_grant = await teamRoleGrant(cast, {
    person_id: cast.owner.person_id,
    role: 'owner',
  });
  const code = await cast.owner.refused('/api/v1/team/take-role', {
    role_grant_id: owner_grant,
  });
  expect(code).toBe('last_owner');
  return owner_grant;
}

async function roleGoesAway(cast: Cast, second: string, manager: Person): Promise<void> {
  await cast.owner.strong();
  const grant = manager.role_grant_id;
  if (grant === null) {
    throw new Error('the manager has no role grant');
  }
  await cast.owner.post('/api/v1/team/take-role', { role_grant_id: grant });
  const me = await manager.get('/api/v1/me');
  expect(at(me, ['roles'])).toEqual([]);
  const day = aFutureDay();
  const code = await manager.refused('/api/v1/sessions/create', {
    studio_id: second,
    service_id: cast.service_id,
    day,
    plan: plan('12:00', 8),
  });
  expect(code).toBe('not_allowed');
}

async function weakOwner(cast: Cast): Promise<void> {
  const owen = await cast.hires('Owen', 'owner');
  const me = await owen.get('/api/v1/me');
  expect(at(me, ['strong'])).toBe(false);
  expect(at(me, ['second_ways'])).toEqual([]);
  const team = await owen.get('/api/v1/team');
  expect(listAt(team, 'items').length).toBeGreaterThan(1);
  const code = await owen.refused('/api/v1/studios/create', {
    language: 'en',
    name: 'Harbour Yoga South',
    style: 'classes',
    time_zone: 'America/New_York',
  });
  expect(code).toBe('needs_strong_sign_in');
}

export function ownerJourney(cast: () => Cast): void {
  it('Owner opens a second studio and hires', async () => {
    const c = cast();
    await seesItLive(c);
    const second = await secondStudio(c);
    const { admin, manager } = await hirePair(c, second);
    await managerPlans(c, second, manager);
    await rolesStayAtTheirStudio(c, second);
    const owner_grant = await ownerKeepsLast(c);
    await adminGives(c, admin, owner_grant);
    await roleGoesAway(c, second, manager);
    await weakOwner(c);
  });
}
