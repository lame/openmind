import { setTimeout as sleep } from 'node:timers/promises';
import type { Owner } from '../worker/studio.ts';
import { send } from './instance.ts';
import { name, PEOPLE_SEEDED, person, SESSIONS_SEEDED, STUDIOS_SEEDED, studio } from './seed.ts';

/** A small random generator, so that each run asks the same. */
export function chance(seed: number): (below: number) => number {
  let state = seed;
  return (below) => {
    state = (state * 1_103_515_245 + 12_345) % 2 ** 31;
    return Math.floor((state / 2 ** 31) * below);
  };
}

export interface Took {
  readonly kind: string;
  readonly isWrite: boolean;
  /** When it should have been sent, in milliseconds from the start. */
  readonly at: number;
  readonly ms: number;
  readonly status: number;
}

type Below = (below: number) => number;
interface Ask {
  readonly kind: string;
  readonly path: string;
  readonly input?: object;
  readonly isPublic?: boolean;
}

const dayAt = (today: string, later: number): string =>
  new Date(Date.parse(today) + later * 86_400_000).toISOString().slice(0, 10);

const week = (today: string, below: Below): string => {
  const from = below(7) * 7;
  const days = `from=${dayAt(today, from)}&to=${dayAt(today, from + 6)}`;
  return `studio_id=${studio(below(STUDIOS_SEEDED))}&${days}`;
};

const someone = (below: Below): string => person(below(PEOPLE_SEEDED));

type Mix = readonly (readonly [number, (below: Below, today: string, tag: string) => Ask])[];

/** What people do at a busy hour, each with its share of a hundred. */
const MIX: Mix = [
  [
    35,
    (below, today) => ({
      kind: 'public week',
      path: `/api/v1/schedule?${week(today, below)}`,
      isPublic: true,
    }),
  ],
  [
    20,
    (below, today) => ({
      kind: 'office week',
      path: `/api/v1/schedule/office?${week(today, below)}`,
    }),
  ],
  [
    12,
    (below) => {
      const typed = name(below(1_680))
        .slice(0, 2 + below(3))
        .toLowerCase();
      return { kind: 'search people', path: `/api/v1/people?search=${typed}` };
    },
  ],
  [3, (below) => ({ kind: 'list people', path: `/api/v1/people?limit=${String(20 + below(30))}` })],
  [10, (below) => ({ kind: 'one person', path: `/api/v1/people/one?person_id=${someone(below)}` })],
  [5, () => ({ kind: 'me', path: '/api/v1/me' })],
  [
    7,
    (below, _today, tag) => ({
      kind: 'tag someone',
      path: '/api/v1/people/tags/add',
      input: { person_id: someone(below), tag_id: tag },
    }),
  ],
  [
    4,
    (below) => ({
      kind: 'add a client',
      path: '/api/v1/people/create',
      input: {
        details: {
          given_name: name(below(1_680)),
          family_name: name(below(1_680)),
          pronouns: '',
          born_on: null,
          language: null,
        },
        email: null,
        phone: null,
      },
    }),
  ],
  [
    4,
    (below, today) => {
      const place = below(STUDIOS_SEEDED);
      return {
        kind: 'plan a class',
        path: '/api/v1/sessions/create',
        input: {
          studio_id: studio(place),
          service_id: `svc_${'1'.padStart(26, '0')}`,
          day: dayAt(today, 60 + below(100)),
          draft: false,
          plan: {
            time: `${String(6 + below(14)).padStart(2, '0')}:${below(2) === 0 ? '00' : '30'}`,
            minutes: 30,
            capacity: 12,
            online_capacity: 0,
            room_id: null,
            // One of its ten, so some are taken already.
            instructor_id: person(place * 10 + below(10)),
          },
        },
      };
    },
  ],
];

/** Instead of some of the public weeks. Whoever is booked pays at the desk. */
const BOOKED = 10;
const BOOKING: Mix = [
  [
    BOOKED,
    (below) => {
      const session = below(SESSIONS_SEEDED);
      return {
        kind: 'book a place',
        path: '/api/v1/desk/book',
        input: {
          studio_id: studio(session % STUDIOS_SEEDED),
          session_id: `ses_${String(session + 1).padStart(26, '0')}`,
          person_id: someone(below),
          when_full: 'add_place',
        },
      };
    },
  ],
  ...MIX.map(([share, make], place) => [place === 0 ? share - BOOKED : share, make] as const),
];

function choose(mix: Mix, below: Below, today: string, tag: string): Ask {
  let left = below(100);
  for (const [share, make] of mix) {
    left -= share;
    if (left < 0) {
      return make(below, today, tag);
    }
  }
  throw new Error('the shares do not make a hundred');
}

async function ask({ path, input, isPublic = false }: Ask, owner: Owner, key: string) {
  const headers = isPublic ? {} : { cookie: owner.cookie() };
  if (input === undefined) {
    return send(path, { headers });
  }
  return send(path, {
    method: 'POST',
    headers: { ...headers, Origin: owner.origin, 'Idempotency-Key': key },
    body: JSON.stringify(input),
  });
}

export interface Plan {
  readonly rate: number;
  readonly seconds: number;
  readonly today: string;
  readonly tag: string;
  /** Whether people are booked too. */
  readonly books?: boolean;
  /** Ends it before `seconds` are over. */
  readonly isOver?: () => boolean;
}

/** Sends at a steady pace, whether or not the answers keep up. A late start counts as waiting. */
export async function run(
  owner: Owner,
  { rate, seconds, today, tag, books = false, isOver = () => false }: Plan,
): Promise<Took[]> {
  const below = chance(7);
  const took: Took[] = [];
  const waiting: Promise<void>[] = [];
  const start = performance.now();
  for (let number = 0; number < rate * seconds && !isOver(); number += 1) {
    const at = (number * 1_000) / rate;
    const early = at - (performance.now() - start);
    if (early > 1) {
      await sleep(early);
    }
    const wanted = choose(books ? BOOKING : MIX, below, today, tag);
    const one = ask(wanted, owner, `load-test-press-${String(number)}`).then(({ status }) => {
      const ms = performance.now() - start - at;
      took.push({ kind: wanted.kind, isWrite: wanted.input !== undefined, at, ms, status });
    });
    waiting.push(one);
  }
  await Promise.all(waiting);
  return took;
}
