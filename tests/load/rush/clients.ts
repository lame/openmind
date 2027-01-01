import { setTimeout as sleep } from 'node:timers/promises';
import { at } from '../../worker/studio.ts';
import type { Answered, Asking, Someone } from './asking.ts';

export interface Client extends Someone {
  readonly person_id: string;
  /** False where nobody can sign in as this person. Then the desk books for them. */
  readonly hasBrowser: boolean;
}

export interface Classes {
  readonly studio_id: string;
  /** The first ones are wanted most. */
  readonly session_ids: readonly string[];
  /** Of the week that everyone looks at. */
  readonly from: string;
  readonly to: string;
}

/** What became of one person's try, as they were told. */
export interface Told {
  readonly client: Client;
  readonly session_id: string;
  readonly state: 'booked' | 'waitlisted' | 'refused' | 'cancelled' | 'broken';
}

type Below = (below: number) => number;

/** How long after the opening this person is there. Half of them come in the first fifth of the time. */
export function arrival(below: Below, withinMs: number): number {
  const share = below(10_000) / 10_000;
  return share < 0.5 ? share * 0.4 * withinMs : (0.2 + (share - 0.5) * 1.6) * withinMs;
}

/** The evening classes go first, and a few are wanted by nearly nobody. */
const choice = (below: Below, classes: Classes): string => {
  const share = below(1_000) / 1_000;
  const place = Math.floor(share * share * classes.session_ids.length);
  return classes.session_ids[place] ?? '';
};

export async function comes(
  asking: Asking,
  client: Client,
  classes: Classes,
  { below, after, isReady }: { below: Below; after: number; isReady: boolean },
): Promise<readonly Told[]> {
  const session_id = choice(below, classes);
  const habits = {
    waits: below(2) === 0,
    isImpatient: below(20) === 0,
    hasTwoTabs: below(30) === 0,
    thinksAgain: below(20) === 0,
    changes: below(20) === 0,
    instead: choice(below, classes),
  };
  await sleep(after);
  const { studio_id } = classes;
  if (!isReady) {
    await looks(asking, client, { classes, session_id });
  }
  const book = pressing(asking, client, { studio_id, session_id });
  const first = await Promise.all([
    book(false),
    ...(habits.hasTwoTabs ? [book(false)] : []),
    ...(habits.isImpatient ? [book(false, true)] : []),
  ]);
  const best = first.find(({ status }) => status === 200) ?? first[0];
  const answer = isFull(best) && habits.waits ? await book(true) : best;
  const state = stateOf(answer);
  if (client.hasBrowser) {
    await asking.ask({ kind: 'my bookings', who: client, path: '/api/v1/me/bookings' });
  }
  return state === 'booked'
    ? later(asking, client, { ...habits, classes, session_id, answer })
    : [{ client, session_id, state }];
}

interface HasBooked {
  readonly classes: Classes;
  readonly session_id: string;
  readonly answer: Answered;
  /** What they ask for where no page tells them what fits. */
  readonly instead: string;
}

/** What some do soon after they booked. */
async function later(
  asking: Asking,
  client: Client,
  about: HasBooked & { thinksAgain: boolean; changes: boolean },
): Promise<readonly Told[]> {
  const { classes, session_id, answer } = about;
  if (about.thinksAgain) {
    await sleep(2_000);
    const { studio_id } = classes;
    return [{ client, session_id, state: await cancels(asking, client, { studio_id, answer }) }];
  }
  if (about.changes) {
    await sleep(1_000);
    return changes(asking, client, about);
  }
  return [{ client, session_id, state: 'booked' }];
}

/** What the pages ask for until the button to book is there. */
async function looks(
  asking: Asking,
  client: Client,
  { classes, session_id }: { classes: Classes; session_id: string },
): Promise<void> {
  const { studio_id, from, to } = classes;
  const week = `studio_id=${studio_id}&from=${from}&to=${to}`;
  await asking.ask({ kind: 'see the week', who: null, path: `/api/v1/schedule?${week}` });
  if (client.hasBrowser) {
    await asking.ask({ kind: 'who am I', who: client, path: '/api/v1/me' });
    const options = `/api/v1/bookings/options?session_id=${session_id}`;
    await asking.ask({ kind: 'open a class', who: client, path: options });
  }
}

/** Sends a wish to book. With `again`, the press before is sent once more, as after a lost answer. */
function pressing(
  asking: Asking,
  client: Client,
  { studio_id, session_id }: { studio_id: string; session_id: string },
): (wait: boolean, again?: boolean) => Promise<Answered> {
  let key = '';
  const { person_id } = client;
  return (wait, again = false) => {
    key = again ? key : asking.newKey();
    const kind = wait ? 'wait in line' : 'book a place';
    const asked = { kind, who: client, key };
    return client.hasBrowser
      ? asking.ask({ ...asked, path: '/api/v1/bookings/create', input: { session_id, wait } })
      : asking.ask({
          ...asked,
          path: '/api/v1/desk/book',
          input: { studio_id, session_id, person_id, when_full: wait ? 'wait' : 'refuse' },
        });
  };
}

const isFull = (got: Answered): boolean => at(got.answer, ['code']) === 'session_full';

function stateOf({ status, answer }: Answered): Told['state'] {
  const state = at(answer, ['state']);
  if (status === 200 && (state === 'booked' || state === 'waitlisted')) {
    return state;
  }
  return status === 409 || status === 400 || status === 422 ? 'refused' : 'broken';
}

async function cancels(
  asking: Asking,
  client: Client,
  { studio_id, answer }: { studio_id: string; answer: Answered },
): Promise<Told['state']> {
  const booking_id = at(answer.answer, ['booking_id']);
  const input = client.hasBrowser ? { booking_id } : { studio_id, booking_id };
  const path = client.hasBrowser ? '/api/v1/bookings/cancel' : '/api/v1/desk/cancel';
  const { status } = await asking.ask({ kind: 'cancel', who: client, path, input });
  return status === 200 ? 'cancelled' : 'broken';
}

/** To one of the other wanted classes, if there is a place. Otherwise they keep what they have. */
async function changes(asking: Asking, client: Client, about: HasBooked): Promise<readonly Told[]> {
  const { classes, session_id } = about;
  const { studio_id } = classes;
  const booking_id = at(about.answer.answer, ['booking_id']);
  const to = client.hasBrowser
    ? await fitting(asking, client, { classes, booking_id: String(booking_id) })
    : about.instead;
  const before = { client, session_id };
  if (to === undefined || to === session_id) {
    return [{ ...before, state: 'booked' }];
  }
  const input = { booking_id, session_id: to };
  const { status } = await asking.ask({
    kind: 'change class',
    who: client,
    path: client.hasBrowser ? '/api/v1/bookings/change' : '/api/v1/desk/change',
    input: client.hasBrowser ? input : { ...input, studio_id },
  });
  switch (status) {
    case 200:
      return [
        { ...before, state: 'cancelled' },
        { client, session_id: to, state: 'booked' },
      ];
    case 409:
      // Somebody was faster.
      return [{ ...before, state: 'booked' }];
    default:
      return [{ ...before, state: 'broken' }];
  }
}

/** The first of the wanted classes that the page offers them. */
async function fitting(
  asking: Asking,
  who: Client,
  { classes, booking_id }: { classes: Classes; booking_id: string },
): Promise<string | undefined> {
  const { from, to, session_ids } = classes;
  const path = `/api/v1/bookings/change-to?booking_id=${booking_id}&from=${from}&to=${to}`;
  const { answer } = await asking.ask({ kind: 'what to change to', who, path });
  const items = at(answer, ['items']);
  const offered = Array.isArray(items)
    ? items.map((one: unknown) => String(at(one, ['session_id'])))
    : [];
  return offered.find((id) => session_ids.includes(id));
}
