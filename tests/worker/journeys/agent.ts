import { createHash } from 'node:crypto';
import { expect, it } from 'vitest';
import { at, mcp, textAt } from '../studio.ts';
import {
  aFutureDay,
  type Caller,
  type Cast,
  classOn,
  listAt,
  type Person,
  plan,
  readAnswer,
  withQuery,
} from './cast.ts';

const REDIRECT = 'http://127.0.0.1:4711/back';
const VERIFIER = 'a-verifier-that-only-the-program-knows-0123456789';

interface Access {
  readonly token: string;
  readonly caller: Caller;
  readonly ip: string;
}

async function addProgram(cast: Cast): Promise<string> {
  await cast.owner.strong();
  const made = await cast.owner.post('/api/v1/agents/programs/add', {
    name: 'Journey Helper',
    redirect_uris: [REDIRECT],
  });
  return textAt(made, 'client_id');
}

async function allowToken(
  cast: Cast,
  person: Person,
  program: string,
  scopes: readonly string[],
): Promise<Access> {
  const challenge = createHash('sha256').update(VERIFIER).digest('base64url');
  const asked = {
    client_id: program,
    redirect_uri: REDIRECT,
    response_type: 'code',
    state: 'journey-state',
    code_challenge: challenge,
    code_challenge_method: 'S256',
    resource: `${cast.origin}/mcp`,
  };
  if (person.role_grant_id !== null) {
    // One factor is enough for a client.
    await person.strong();
  }
  const allowed = await person.post('/api/v1/agents/allow', { asked, scopes, days: 30 });
  const code = new URL(textAt(allowed, 'address')).searchParams.get('code') ?? '';
  expect(code).not.toBe('');
  const form = {
    grant_type: 'authorization_code',
    code,
    client_id: program,
    redirect_uri: REDIRECT,
    code_verifier: VERIFIER,
    resource: asked.resource,
  };
  const response = await cast.raw('/oauth/token', {
    method: 'POST',
    headers: {
      'Content-Type': 'application/x-www-form-urlencoded',
      'CF-Connecting-IP': person.ip,
    },
    body: new URLSearchParams(form).toString(),
  });
  const token = textAt(await readAnswer(response, 'oauth token'), 'access_token');
  return { token, caller: cast.bearer(token, person.ip), ip: person.ip };
}

function schedulePath(cast: Cast, from: string, to: string): string {
  return withQuery('/api/v1/schedule', {
    studio_id: cast.studio_id,
    from,
    to,
  });
}

function officePath(cast: Cast, from: string, to: string): string {
  return withQuery('/api/v1/schedule/office', {
    studio_id: cast.studio_id,
    from,
    to,
  });
}

async function managerToken(cast: Cast, program: string): Promise<void> {
  const manager = await cast.hires('Gina', 'manager');
  const key = await manager.refused('/api/v1/agents/keys/create', {
    name: 'Manager key',
    scopes: ['read_public'],
    days: 30,
  });
  expect(key).toBe('not_allowed');
  const access = await allowToken(cast, manager, program, [
    'read_public',
    'read_studio',
    'draft',
    'edit_schedule',
  ]);
  const day = aFutureDay();
  const seeded = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id: cast.service_id,
    day,
    time: '06:00',
    capacity: 4,
  });
  const office = await access.caller.get(officePath(cast, day, day));
  const inOffice = listAt(office, 'items').map((one) => textAt(one, 'session_id'));
  expect(inOffice).toContain(seeded);
  const publicDay = await access.caller.get(schedulePath(cast, day, day));
  const inPublic = listAt(publicDay, 'items').map((one) => textAt(one, 'session_id'));
  expect(inPublic).toContain(seeded);
  expect(await access.caller.refused('/api/v1/people')).toBe('not_allowed');
  const people = await manager.get('/api/v1/people');
  expect(listAt(people, 'items').length).toBeGreaterThan(0);
  await proposeAndApply(cast, manager, access.caller, day);
}

async function adminToken(cast: Cast, program: string): Promise<void> {
  const admin = await cast.hires('Abel', 'admin');
  const access = await allowToken(cast, admin, program, ['read_studio', 'read_people']);
  expect(listAt(await admin.get('/api/v1/team'), 'items').length).toBeGreaterThan(0);
  expect(await access.caller.refused('/api/v1/team')).toBe('needs_person');
}

async function proposeAndApply(
  cast: Cast,
  manager: Person,
  token: Caller,
  day: string,
): Promise<void> {
  const proposed = await token.post('/api/v1/change-sets/propose', {
    title: 'An extra morning class',
    changes: [
      {
        action: 'create_session',
        input: {
          studio_id: cast.studio_id,
          service_id: cast.service_id,
          day,
          plan: plan('07:00', 8),
        },
      },
    ],
  });
  expect(at(proposed, ['needs_person'])).toBe(true);
  const change_set_id = textAt(proposed, 'change_set_id');
  const preview_hash = textAt(proposed, 'preview_hash');
  const alone = await token.refused('/api/v1/change-sets/apply', {
    change_set_id,
    preview_hash,
  });
  expect(alone).toBe('needs_person');
  const applied = await manager.post('/api/v1/change-sets/apply', {
    change_set_id,
    preview_hash,
  });
  const session_id = textAt(applied, 'answers', 0, 'session_id');
  const scheduled = await cast.owner.get(schedulePath(cast, day, day));
  const found = listAt(scheduled, 'items').find((one) => textAt(one, 'session_id') === session_id);
  expect(at(found, ['session_id'])).toBe(session_id);
}

async function grantOf(cast: Cast, person_id: string): Promise<string> {
  const grants = await cast.owner.get('/api/v1/agents/grants');
  const found = listAt(grants, 'items').find((one) => textAt(one, 'person_id') === person_id);
  if (found === undefined) {
    throw new Error(`no grant for ${person_id}`);
  }
  return textAt(found, 'api_grant_id');
}

async function frontDeskToken(cast: Cast, program: string): Promise<void> {
  const fred = await cast.hires('Fred', 'front_desk');
  const key = await fred.refused('/api/v1/agents/keys/create', {
    name: 'Front desk key',
    scopes: ['read_public'],
    days: 30,
  });
  expect(key).toBe('not_allowed');
  const access = await allowToken(cast, fred, program, [
    'read_people',
    'read_studio',
    'draft',
    'edit_schedule',
    'book_for_people',
    'book_for_me',
  ]);
  const day = aFutureDay();
  const planned = await access.caller.refused('/api/v1/sessions/create', {
    studio_id: cast.studio_id,
    service_id: cast.service_id,
    day,
    plan: plan('08:00', 8),
  });
  expect(planned).toBe('not_allowed');
  const clients = await access.caller.get('/api/v1/people');
  expect(listAt(clients, 'items').length).toBeGreaterThan(0);
  const grant = await grantOf(cast, fred.person_id);
  const role_grant = fred.role_grant_id;
  if (role_grant === null) {
    throw new Error('Fred has no role grant');
  }
  await cast.owner.strong();
  await cast.owner.post('/api/v1/team/take-role', {
    role_grant_id: role_grant,
  });
  expect(await access.caller.refused('/api/v1/people')).toBe('not_allowed');
  await cast.owner.post('/api/v1/agents/grants/end', { api_grant_id: grant });
  const ended = await cast.raw('/api/v1/people', {
    headers: { Authorization: `Bearer ${access.token}`, 'CF-Connecting-IP': fred.ip },
  });
  expect({ code: textAt(await ended.json(), 'code'), status: ended.status }).toEqual({
    code: 'needs_sign_in',
    status: 401,
  });
}

async function agentTool(
  cast: Cast,
  access: Access,
  name: string,
  input: object,
): Promise<unknown> {
  const response = await mcp(cast.server, access.token, { name, input, ip: access.ip });
  const answer: unknown = await response.json();
  expect(response.status, JSON.stringify(answer)).toBe(200);
  return JSON.parse(textAt(answer, 'result', 'content', 0, 'text'));
}

async function clientToken(cast: Cast, program: string): Promise<void> {
  const cara = await cast.client('cara.agent@example.com');
  const key = await cara.refused('/api/v1/agents/keys/create', {
    name: 'Client key',
    scopes: ['read_public'],
    days: 30,
  });
  expect(key).toBe('not_allowed');
  const access = await allowToken(cast, cara, program, [
    'read_public',
    'my_schedule',
    'book_for_me',
  ]);
  await cast.owner.post('/api/v1/passes/give', {
    person_id: cara.person_id,
    product_id: cast.product_id,
  });
  const day = aFutureDay();
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id: cast.service_id,
    day,
    time: '16:00',
    capacity: 5,
  });
  const listed = await agentTool(cast, access, 'get_schedule', {
    studio_id: cast.studio_id,
    from: day,
    to: day,
  });
  const found = listAt(listed, 'items').find((one) => textAt(one, 'session_id') === session_id);
  expect(at(found, ['session_id'])).toBe(session_id);
  const done = await agentTool(cast, access, 'run_action', {
    name: 'book_session',
    input: { session_id },
    idempotency_key: 'once',
  });
  expect(at(done, ['type'])).toBe('done');
  const booked = at(done, ['answer']);
  expect(at(booked, ['state'])).toBe('booked');
  const mine = await access.caller.get('/api/v1/me/bookings');
  expect(at(mine, ['coming', 0, 'booking_id'])).toBe(textAt(booked, 'booking_id'));
  const theirs = await cast.owner.get('/api/v1/people/bookings', {
    person_id: cara.person_id,
  });
  expect(at(theirs, ['coming', 0, 'state'])).toBe('booked');
  const other = await cast.client('otto.agent@example.com');
  const refused = await access.caller.refused('/api/v1/bookings/create', {
    session_id,
    person_id: other.person_id,
  });
  expect(refused).toBe('not_found');
}

export function agentJourney(cast: () => Cast): void {
  it('Agent proposes and a person agrees', async () => {
    const c = cast();
    const program = await addProgram(c);
    await managerToken(c, program);
    await adminToken(c, program);
    await frontDeskToken(c, program);
    await clientToken(c, program);
  });
}
