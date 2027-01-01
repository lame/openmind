import type { DatabaseSync } from 'node:sqlite';
import { like, type Made } from './copies.ts';
import { id, person } from './ids.ts';
import type { Model } from './opening.ts';
import { USES } from './size.ts';
import { type Trails, trails } from './trails.ts';

const DAY = 86_400_000;

export interface Visit {
  readonly booking_id: string;
  readonly session_id: string;
  readonly studio_id: string;
  /** The number of the person, and of this visit of theirs. */
  readonly whose: number;
  readonly visit: number;
  readonly starts: number;
  /** How many there were so far. */
  readonly bookings: number;
}

interface Sold {
  readonly number: number;
  readonly whose: number;
  readonly studio_id: string;
  readonly at: number;
}

export interface Writer {
  readonly visit: (visit: Visit) => void;
  readonly pass: (sold: Sold) => void;
}

/** Writes a visit with all that a real one leaves: what was paid, used, earned, told and answered. */
export function writer(db: DatabaseSync, model: Model, now: number): Writer {
  const isModel = `booking_id = '${model.booking_id}'`;
  const booking = like(db, 'bookings', isModel, [
    ...['booking_id', 'session_id', 'person_id', 'state', 'checked_in_at', 'created_at'],
  ]);
  const use = like(db, 'entitlement_uses', isModel, [
    ...['use_id', 'entitlement_id', 'booking_id', 'at'],
  ]);
  const earned = db.prepare('INSERT INTO earned_uses (use_id, at) VALUES (?, ?)');
  const trail = trails(db, model);
  const post = books(db);
  const pass = passes(db, model, { trail, post });
  const visit = (about: Visit) => {
    const { booking_id, session_id, studio_id, whose, starts, bookings } = about;
    const isPast = starts < now;
    // Three days ahead, and nobody has booked in the future.
    const made = Math.min(starts - 3 * DAY, now - DAY);
    const number = whose * 1_000 + Math.floor(about.visit / USES) + 1;
    if (about.visit % USES === 0) {
      pass({ number, whose, studio_id, at: made - DAY });
    }
    const person_id = person(whose);
    const state = isPast ? 'attended' : 'booked';
    const checked_in_at = isPast ? starts : null;
    booking({ booking_id, session_id, person_id, state, checked_in_at, created_at: made });
    const use_id = id('use', bookings);
    const entitlement_id = id('pas', number);
    use({ use_id, entitlement_id, booking_id, at: made });
    const ids = { booking_id, session_id, studio_id, person_id, entitlement_id };
    trail.booked(ids, { number: bookings, at: made });
    if (isPast) {
      trail.came(ids, { number: bookings, at: starts });
      earned.run(use_id, starts + DAY);
      const worth = model.price / USES;
      const key = id('jrn', bookings);
      const entry = { key, kind: 'revenue_earned', studio_id, at: starts };
      post(entry, ['deferred_revenue', 'revenue_classes', worth]);
    } else {
      trail.isComing(ids, { number: bookings, at: made });
    }
  };
  return { visit, pass };
}

type Account = 'receivable' | 'deferred_revenue' | 'cash_on_hand' | 'revenue_classes';
type Post = (
  entry: { key: string; kind: string; studio_id: string; at: number },
  line: readonly [Account, Account, number],
) => void;

/** The books: what one account gets, another one gives. */
function books(db: DatabaseSync): Post {
  const entry: Made = like(db, 'journal_entries', "kind = 'sale'", [
    ...['entry_id', 'studio_id', 'on_day', 'kind', 'source_kind', 'source_id', 'created_at'],
  ]);
  const line = db.prepare(
    'INSERT INTO journal_lines (entry_id, line, account, amount_cents) VALUES (?, ?, ?, ?)',
  );
  return ({ key, kind, studio_id, at }, [gets, gives, cents]) => {
    const on_day = new Date(at).toISOString().slice(0, 10);
    const source = { source_kind: 'use', source_id: key };
    entry({ entry_id: key, studio_id, on_day, kind, ...source, created_at: at });
    line.run(key, 1, gets, cents);
    line.run(key, 2, gives, -cents);
  };
}

/** A pass that was paid in cash, as the model's was. */
function passes(
  db: DatabaseSync,
  model: Model,
  { trail, post }: { trail: Trails; post: Post },
): (sold: Sold) => void {
  const isModel = `order_id = '${model.order_id}'`;
  const order = like(db, 'orders', isModel, [
    ...['order_id', 'number', 'studio_id', 'buyer_id', 'created_at', 'paid_at'],
  ]);
  const line = like(db, 'order_lines', isModel, [
    ...['order_line_id', 'order_id', 'for_person_id', 'fulfilled_at'],
  ]);
  const payment = like(db, 'payments', isModel, [
    ...['payment_id', 'order_id', 'idempotency_key', 'created_at', 'settled_at'],
  ]);
  const pass = like(db, 'entitlements', `person_id = '${model.person_id}'`, [
    ...['entitlement_id', 'person_id', 'source_id', 'created_at'],
  ]);
  let count = 1_000;
  return ({ number, whose, studio_id, at }) => {
    count += 1;
    const person_id = person(whose);
    const order_id = id('ord', number);
    const order_line_id = id('oln', number);
    const times = { created_at: at, paid_at: at, settled_at: at, fulfilled_at: at };
    order({ ...times, order_id, number: count, studio_id, buyer_id: person_id });
    line({ ...times, order_line_id, order_id, for_person_id: person_id });
    const payment_id = id('pay', number);
    payment({ ...times, payment_id, order_id, idempotency_key: payment_id });
    const entitlement_id = id('pas', number);
    pass({ ...times, entitlement_id, person_id, source_id: order_line_id });
    trail.sold(
      { order_id, order_line_id, payment_id, entitlement_id, person_id, studio_id },
      { number, at },
    );
    const key = (part: number) => id('jrn', 1_000_000_000 + number * 2 + part);
    const entry = { studio_id, at };
    post({ ...entry, key: key(0), kind: 'sale' }, ['receivable', 'deferred_revenue', model.price]);
    post({ ...entry, key: key(1), kind: 'payment' }, ['cash_on_hand', 'receivable', model.price]);
  };
}
