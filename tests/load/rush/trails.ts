import type { DatabaseSync } from 'node:sqlite';
import { type Traced, traced, type Values } from './copies.ts';
import { id, secretOf } from './ids.ts';
import type { Model } from './opening.ts';

const DAY = 86_400_000;

type Ids = Readonly<Partial<Record<keyof typeof NAMES, string>>>;
type Write = (ids: Ids, about: { number: number; at: number }) => void;

/** What each step leaves beside its own records: the history, the kept answers, and the emails. */
export interface Trails {
  readonly joined: Write;
  readonly sold: Write;
  readonly booked: Write;
  /** Only the newest of these are kept for each person, so those of visits to come. */
  readonly isComing: Write;
  readonly came: Write;
}

/** Each id has its place in the lists that are replaced. */
const NAMES = {
  booking_id: 0,
  session_id: 1,
  person_id: 2,
  studio_id: 3,
  order_id: 4,
  order_line_id: 5,
  payment_id: 6,
  entitlement_id: 7,
} as const;

const asList = (ids: Ids, otherwise: readonly string[]): readonly string[] =>
  Object.entries(NAMES).map(([name, place]) => {
    const own: unknown = Reflect.get(ids, name);
    return typeof own === 'string' ? own : (otherwise[place] ?? '');
  });

export function trails(db: DatabaseSync, model: Model): Trails {
  const known = asList({ ...model, ...bought(db, model) }, []);
  const { person_id, order_id, booking_id } = model;
  const events = (where: string) => traced(db, { table: 'events', where, counted: 'seq' }, known);
  const receipts = (where: string) => traced(db, { table: 'command_receipts', where }, known);
  const effects = (where: string) => traced(db, { table: 'effects', where }, known);
  const has = (column: string, text: string) => `${column} LIKE '%${text}%'`;
  const joined = [
    events(`kind = 'PersonJoined' AND subject_id = '${person_id}'`),
    receipts(`command = 'create_person' AND ${has('answer_json', person_id)}`),
  ];
  const sold = [
    events(has('event_json', order_id)),
    receipts(has('answer_json', order_id)),
    effects(has('effect_json', order_id)),
  ];
  const tell = effects(`kind = 'TellOfBookings' AND ${has('effect_json', person_id)}`);
  const booked = [
    events(`${has('event_json', booking_id)} AND event_json NOT LIKE '%attended%'`),
    receipts(has('answer_json', booking_id)),
    tell,
  ];
  const news = traced(
    db,
    { table: 'booking_news', where: `booking_id = '${booking_id}'`, counted: 'news_id' },
    known,
  );
  const came = [
    events(`${has('event_json', booking_id)} AND event_json LIKE '%attended%'`),
    receipts("command = 'check_in'"),
  ];
  const all =
    (parts: readonly Traced[], kind: number): Write =>
    (ids, { number, at }) => {
      for (const [part, write] of parts.entries()) {
        write(asList(ids, known), (row) => fresh(kind + number * 100 + part * 10 + row, at));
      }
    };
  return {
    joined: all(joined, 10_000_000_000),
    sold: all(sold, 20_000_000_000),
    booked: all(booked, 0),
    isComing: (ids, { number, at }) => {
      news(asList(ids, known), () => ({ at, effect_id: id('eff', number * 100 + 20) }));
    },
    came: (ids, about) => {
      all(came, 60)(ids, about);
      const [starts_at, at] = [about.at, about.at - DAY].map((ms) => new Date(ms).toISOString());
      const visit = { booking: ids.booking_id, starts_at, at };
      tell(asList(ids, known), () => ({
        ...fresh(about.number * 100 + 50, about.at - DAY),
        kind: 'RemindOfVisit',
        effect_json: JSON.stringify({ kind: 'RemindOfVisit', about: visit }),
      }));
    },
  };
}

/** What may be there only once, and when it was. A table takes what it has of these. */
const fresh = (number: number, at: number): Values => ({
  at,
  created_at: at,
  run_after: at,
  give_up_at: at + DAY,
  idempotency_key: id('key', number),
  request_hash: secretOf(number),
  effect_id: id('eff', number),
  // As long as the real ones, which name the person or the order, and the time.
  once_key: `tell_of_bookings:${id('per', number)}:${String(at)}`,
  state: 'done',
  attempt: 1,
});

/** What the model's order brought. */
function bought(db: DatabaseSync, { order_id, person_id }: Model): Ids {
  const one = (sql: string, about: string): string => {
    const found: unknown = db.prepare(sql).get(about)?.['id'];
    if (typeof found !== 'string') {
      throw new Error(`nothing for ${sql}`);
    }
    return found;
  };
  return {
    order_line_id: one('SELECT order_line_id AS id FROM order_lines WHERE order_id = ?', order_id),
    payment_id: one('SELECT payment_id AS id FROM payments WHERE order_id = ?', order_id),
    entitlement_id: one(
      'SELECT entitlement_id AS id FROM entitlements WHERE person_id = ?',
      person_id,
    ),
  };
}
