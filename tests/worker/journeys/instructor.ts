import { expect, it } from 'vitest';
import { at, textAt } from '../studio.ts';
import {
  aFutureDay,
  book,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  makeClient,
  makeService,
  type Person,
  withQuery,
} from './cast.ts';

interface Cover {
  readonly cast: Cast;
  readonly ivo: Person;
  readonly uma: Person;
  readonly manager: Person;
  readonly day: string;
  readonly session_id: string;
  readonly other_id: string;
  readonly cora: string;
}

const CORA = 'cora.booked@example.com';

async function profile(cast: Cast, person: Person, name: string, position: number): Promise<void> {
  await cast.owner.post('/api/v1/instructors/set', {
    person_id: person.person_id,
    copy: { en: { name, summary: 'Teaches gentle classes.' } },
    position,
    published: true,
  });
}

async function bookedClient(cast: Cast, session_id: string): Promise<string> {
  const person_id = await makeClient(cast.owner, 'Cora', CORA);
  await cast.owner.post('/api/v1/passes/give', {
    person_id,
    product_id: cast.product_id,
  });
  const booked = await book(cast.owner, { studio_id: cast.studio_id, session_id, person_id });
  expect(at(booked, ['state'])).toBe('booked');
  return person_id;
}

async function openCover(cast: Cast): Promise<Cover> {
  const ivo = await cast.hires('Ivo', 'instructor');
  const uma = await cast.hires('Uma', 'instructor');
  const manager = await cast.hires('Mina', 'manager');
  await profile(cast, ivo, 'Ivo', 1);
  await profile(cast, uma, 'Uma', 2);
  const service_id = await makeService(cast.owner, { name: 'Cover flow' });
  await cast.owner.post('/api/v1/services/teachers/set', {
    service_id,
    person_ids: [ivo.person_id, uma.person_id],
  });
  const day = aFutureDay();
  const session_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day,
    time: '18:00',
    capacity: 5,
    instructor_id: ivo.person_id,
  });
  const other_id = await classOn(cast.owner, {
    studio_id: cast.studio_id,
    service_id,
    day: dayPlus(day, 1),
    time: '18:00',
    capacity: 5,
    instructor_id: uma.person_id,
  });
  const cora = await bookedClient(cast, session_id);
  const rules = await cast.owner.get('/api/v1/studios/substitute-rules', {
    studio_id: cast.studio_id,
  });
  await cast.owner.post('/api/v1/studios/substitute-rules/set', {
    studio_id: cast.studio_id,
    version: at(rules, ['version']),
    rules: { needs_approval: true, warn_hours: 24 },
  });
  return { cast, ivo, uma, manager, day, session_id, other_id, cora };
}

function rosterPath(cast: Cast, session_id: string): string {
  return withQuery('/api/v1/desk/roster', { studio_id: cast.studio_id, session_id });
}

async function ivoRefusals(cover: Cover): Promise<void> {
  const { cast, ivo, other_id } = cover;
  const own = await ivo.get(rosterPath(cast, cover.session_id));
  expect(at(own, ['items', 0, 'person_id'])).toBe(cover.cora);
  expect(await ivo.refused(rosterPath(cast, other_id))).toBe('not_allowed');
  expect(await ivo.refused('/api/v1/people')).toBe('not_allowed');
  const selling = await ivo.refused('/api/v1/desk/sale/start', {
    studio_id: cast.studio_id,
    buyer_id: cover.cora,
    lines: [{ product_id: cast.product_id }],
  });
  expect(selling).toBe('not_allowed');
}

async function umaAnswers(cover: Cover): Promise<string> {
  const { cast, uma } = cover;
  const asked = await ivoAsks(cover);
  const list = await uma.get('/api/v1/substitutes', { studio_id: cast.studio_id });
  const found = listAt(list, 'items').find((one) => textAt(one, 'substitution_id') === asked);
  if (found === undefined) {
    throw new Error('Uma does not see the substitute request');
  }
  expect(at(found, ['state'])).toBe('open');
  expect(at(found, ['can_answer'])).toBe(true);
  const answered = await uma.post('/api/v1/substitutes/answer', {
    studio_id: cast.studio_id,
    substitution_id: asked,
    version: at(found, ['version']),
    yes: true,
  });
  expect(at(answered, ['state'])).toBe('waiting');
  return asked;
}

async function ivoAsks(cover: Cover): Promise<string> {
  const { cast, ivo } = cover;
  cast.mails.expect(cover.uma.email, 'Can you give this class?');
  // She booked less than a minute ago, so one email tells both, with who teaches by then.
  cast.mails.expect(CORA, 'You are booked', 'With Uma');
  const asked = await ivo.post('/api/v1/substitutes/ask', {
    studio_id: cast.studio_id,
    session_id: cover.session_id,
    note: 'I have a cold',
  });
  expect(at(asked, ['asked'])).toBe(1);
  return textAt(asked, 'substitution_id');
}

async function managerAgrees(cover: Cover, substitution_id: string): Promise<void> {
  const { cast, manager } = cover;
  const list = await manager.get('/api/v1/substitutes', { studio_id: cast.studio_id });
  const found = listAt(list, 'items').find(
    (one) => textAt(one, 'substitution_id') === substitution_id,
  );
  if (found === undefined) {
    throw new Error('the manager does not see the substitute request');
  }
  expect(at(found, ['state'])).toBe('waiting');
  expect(at(found, ['taken_by', 'person_id'])).toBe(cover.uma.person_id);
  expect(at(found, ['can_decide'])).toBe(true);
  const decision = {
    studio_id: cast.studio_id,
    substitution_id,
    version: at(found, ['version']),
    accept: true,
  };
  for (const one of [cover.ivo, cover.uma]) {
    expect(await one.refused('/api/v1/substitutes/decide', decision)).toBe('not_allowed');
  }
  await manager.post('/api/v1/substitutes/decide', decision);
}

async function handover(cover: Cover): Promise<void> {
  const { cast, ivo, uma, day } = cover;
  const schedule = await cast.owner.get('/api/v1/schedule', {
    studio_id: cast.studio_id,
    from: day,
    to: day,
  });
  const item = listAt(schedule, 'items').find(
    (one) => textAt(one, 'session_id') === cover.session_id,
  );
  expect(at(item, ['instructor_id'])).toBe(uma.person_id);
  const roster = await uma.get(rosterPath(cast, cover.session_id));
  expect(at(roster, ['items', 0, 'person_id'])).toBe(cover.cora);
  expect(await ivo.refused(rosterPath(cast, cover.session_id))).toBe('not_allowed');
}

export function instructorJourney(cast: () => Cast): void {
  it('Instructor finds a substitute', async () => {
    const cover = await openCover(cast());
    await ivoRefusals(cover);
    const substitution_id = await umaAnswers(cover);
    await managerAgrees(cover, substitution_id);
    await handover(cover);
  });
}
