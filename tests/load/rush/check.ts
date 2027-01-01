import { at } from '../../worker/studio.ts';
import type { Asking, Someone } from './asking.ts';
import type { Client, Told } from './clients.ts';
import { PLACES } from './size.ts';

/** What is wrong once the rush is over. Nothing of it may ever be there. */
export interface Found {
  readonly wrongs: readonly string[];
  readonly booked: number;
  readonly waiting: number;
  readonly fullClasses: number;
  /** Everyone who has a place. */
  readonly holders: readonly string[];
}

interface Line {
  readonly person_id: string;
  readonly state: string;
}

const linesOf = (answer: unknown): readonly Line[] => {
  const items = at(answer, ['items']);
  if (!Array.isArray(items)) {
    throw new Error(`no list: ${JSON.stringify(answer)}`);
  }
  return items.map((one: unknown) => ({
    person_id: String(at(one, ['person_id'])),
    state: String(at(one, ['state'])),
  }));
};

const TAKES_A_PLACE: readonly string[] = ['booked', 'held', 'offered', 'attended'];

/** Whether the places of one class are given to as many as there are, and to nobody else. */
function places(lines: readonly Line[], told: readonly Told[], name: string): string[] {
  const wrongs: string[] = [];
  const held = lines.filter(({ state }) => TAKES_A_PLACE.includes(state));
  if (held.length > PLACES) {
    wrongs.push(`${name}: OVERSOLD, ${held.length} people for ${PLACES} places`);
  }
  if (new Set(lines.map(({ person_id }) => person_id)).size !== lines.length) {
    wrongs.push(`${name}: someone is on the list twice`);
  }
  // Whoever cancelled left a place, and whoever waited got it. So a full class stays full, or has as
  // many empty places as people who cancelled.
  const empty = PLACES - held.length;
  const count = (state: Told['state']) => told.filter((one) => one.state === state).length;
  if (empty > 0 && lines.some(({ state }) => state === 'waitlisted')) {
    wrongs.push(`${name}: ${empty} places are empty while people wait`);
  }
  if (empty > count('cancelled') && count('refused') > 0) {
    wrongs.push(`${name}: people were told that it is full, and ${empty} places are empty`);
  }
  const asked = new Set(told.map(({ client }) => client.person_id));
  if (lines.some(({ person_id }) => !asked.has(person_id))) {
    wrongs.push(`${name}: someone is on the list who never asked`);
  }
  return wrongs;
}

/** Whether each has what they were told. */
function tales(lines: readonly Line[], told: readonly Told[], name: string): string[] {
  const wrongs: string[] = [];
  const states = new Map(lines.map(({ person_id, state }) => [person_id, state]));
  for (const { client, state } of told) {
    const now = states.get(client.person_id) ?? 'gone';
    const fits: Record<Told['state'], readonly string[]> = {
      booked: ['booked'],
      waitlisted: ['waitlisted', 'booked', 'offered'],
      refused: ['gone', 'cancelled'],
      cancelled: ['gone', 'cancelled'],
      // Whatever is true, they do not know it.
      broken: [],
    };
    if (!fits[state].includes(now)) {
      wrongs.push(`${name}: told "${state}", and it is "${now}"`);
    }
  }
  return wrongs;
}

/** Looks at every wanted class, as the desk sees it. */
export async function classes(
  asking: Asking,
  owner: Someone,
  about: { studio_id: string; session_ids: readonly string[]; told: readonly Told[] },
): Promise<Found> {
  const wrongs: string[] = [];
  const all: Line[] = [];
  let fullClasses = 0;
  for (const [number, session_id] of about.session_ids.entries()) {
    const path = `/api/v1/desk/roster?studio_id=${about.studio_id}&session_id=${session_id}`;
    const lines = linesOf((await asking.ask({ kind: 'check', who: owner, path })).answer);
    const own = about.told.filter((one) => one.session_id === session_id);
    const name = `class ${String(number + 1)}`;
    wrongs.push(...places(lines, own, name), ...tales(lines, own, name));
    fullClasses += lines.filter(({ state }) => state === 'booked').length >= PLACES ? 1 : 0;
    all.push(...lines);
  }
  const of = (state: string) => all.filter((line) => line.state === state);
  const holders = of('booked').map(({ person_id }) => person_id);
  return { wrongs, booked: holders.length, waiting: of('waitlisted').length, fullClasses, holders };
}

/** The visits left on all passes of someone. */
async function left(asking: Asking, owner: Someone, person_id: string): Promise<number> {
  const path = `/api/v1/people/passes?person_id=${person_id}`;
  const { answer } = await asking.ask({ kind: 'check', who: owner, path });
  const items = at(answer, ['items']);
  const counts = Array.isArray(items) ? items.map((one: unknown) => Number(at(one, ['left']))) : [];
  return counts.reduce((sum, count) => sum + count, 0);
}

export async function visitsLeft(
  asking: Asking,
  owner: Someone,
  people: readonly Client[],
): Promise<Map<string, number>> {
  const all = new Map<string, number>();
  for (const { person_id } of people) {
    all.set(person_id, await left(asking, owner, person_id));
  }
  return all;
}

/** One visit for a place, and none for the line or for anyone else. Ten more for each pass bought. */
export function visits(
  before: ReadonlyMap<string, number>,
  after: ReadonlyMap<string, number>,
  due: ReadonlyMap<string, number>,
): string[] {
  const wrong = [...due].filter(
    ([person_id, change]) => (after.get(person_id) ?? 0) - (before.get(person_id) ?? 0) !== change,
  );
  const first = wrong[0];
  if (first === undefined) {
    return [];
  }
  const [person_id, change] = first;
  const was = (after.get(person_id) ?? 0) - (before.get(person_id) ?? 0);
  return [
    `${String(wrong.length)} people have a wrong number of visits left. The first: ${String(was)} in place of ${String(change)}`,
  ];
}

/** What each of them has paid by card so far, by their own list: one amount for each payment. */
export async function paid(
  asking: Asking,
  people: readonly Client[],
): Promise<Map<string, readonly number[]>> {
  const all = new Map<string, readonly number[]>();
  for (const who of people.filter(({ hasBrowser }) => hasBrowser)) {
    const { answer } = await asking.ask({ kind: 'check', who, path: '/api/v1/me/orders' });
    const orders = at(answer, ['items']);
    const payments = (Array.isArray(orders) ? orders : []).flatMap((order: unknown): unknown[] => {
      const made = at(order, ['payments']);
      return Array.isArray(made) ? made : [];
    });
    const own = payments.filter((one) => at(one, ['with']) === 'card');
    all.set(
      who.person_id,
      own.map((one) => Number(at(one, ['amount']))),
    );
  }
  return all;
}

/** Each of them bought one pass, so there is one payment more, and it has the right amount. */
export function charges(
  before: ReadonlyMap<string, readonly number[]>,
  after: ReadonlyMap<string, readonly number[]>,
  due: ReadonlyMap<string, number>,
): string[] {
  const sum = (amounts: readonly number[] = []) => amounts.reduce((all, one) => all + one, 0);
  const wrong = [...after].filter(([person_id, now]) => {
    const was = before.get(person_id) ?? [];
    return now.length !== was.length + 1 || sum(now) !== sum(was) + (due.get(person_id) ?? 0);
  });
  return wrong.length === 0 ? [] : [`${String(wrong.length)} people did not pay exactly once`];
}
