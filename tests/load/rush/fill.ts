import { createHash } from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';
import { seedPeople } from '../seed.ts';
import { like, type Made } from './copies.ts';
import { id, person, secretOf, studio } from './ids.ts';
import type { Model } from './opening.ts';
import { PLACES, type Size, TODAY_CLASSES } from './size.ts';
import { trails } from './trails.ts';
import { writer } from './visits.ts';

const DAY = 86_400_000;

interface Filled {
  /** Those of today, whose people are checked in. */
  readonly today: readonly { studio_id: string; session_id: string; booking_id: string }[];
  readonly bookings: number;
}

/**
 * Fills the database of a new studio, while its server is stopped. The first `active` people have a
 * pass with visits left: the rushes take theirs from these.
 */
export function fill(
  file: string,
  size: Size & { active: number },
  model: Model,
  now: number,
): Filled {
  const db = new DatabaseSync(file);
  db.exec('PRAGMA synchronous = OFF; PRAGMA cache_size = -400000; BEGIN');
  // So that nothing of this is written into the list of changes. The copy for reports begins anew.
  db.exec("DELETE FROM _ledger_readers; UPDATE jobs SET next_at = 0 WHERE job = 'tend_reports'");
  const places = makeStudios(db, size, model);
  seedPeople(db, now, size.people, id);
  letIn(db, size, now);
  const { joined } = trails(db, model);
  for (let number = 0; number < size.people; number += 1) {
    joined({ person_id: person(number) }, { number, at: now - size.days * DAY });
  }
  const visits = new Uint32Array(size.people);
  const write = writer(db, model, now);
  const plan = planner(db, model);
  const today = [];
  let bookings = 0;
  for (const [number, held] of [...schedule(size, now)].entries()) {
    const session_id = id('ses', number + 1);
    const studio_id = places[held.place] ?? '';
    plan(held, { session_id, studio_id });
    for (let guest = 0; guest < held.booked; guest += 1) {
      // Seven apart, so nobody is in a class twice.
      const whose = (number * 13 + guest * 7) % size.people;
      const visit = visits[whose] ?? 0;
      visits[whose] = visit + 1;
      bookings += 1;
      const booking_id = id('bkg', bookings);
      const ids = { booking_id, session_id, studio_id };
      write.visit({ ...ids, whose, visit, starts: held.starts, bookings });
      if (held.when === 'today') {
        today.push(ids);
      }
    }
  }
  // Whatever they used up before, those who come now have a pass.
  for (let whose = 0; whose < size.active; whose += 1) {
    write.pass({ number: whose * 1_000 + 999, whose, studio_id: model.studio_id, at: now - DAY });
  }
  // The nightly work would begin in the middle of one of the rushes, and only in some runs.
  db.prepare('UPDATE jobs SET next_at = ? WHERE job IN (?, ?, ?)').run(
    now + DAY,
    ...['back_up', 'try_backup', 'check_books'],
  );
  db.exec('COMMIT');
  db.close();
  return { today, bookings };
}

/** Writes a class, with who teaches it. */
function planner(
  db: DatabaseSync,
  model: Model,
): (held: Held, ids: { session_id: string; studio_id: string }) => void {
  const classes: Made = like(db, 'sessions', `session_id = '${model.session_id}'`, [
    ...['session_id', 'studio_id', 'starts_at', 'ends_at', 'local_on', 'local_time'],
    ...['capacity', 'state'],
  ]);
  const staff = db.prepare(
    "INSERT INTO session_staff (session_id, person_id, duty) VALUES (?, ?, 'lead')",
  );
  return ({ place, slot, starts, when }, ids) => {
    const [local_on = '', time = ''] = new Date(starts).toISOString().split('T');
    classes({
      ...ids,
      starts_at: starts,
      ends_at: starts + 3_600_000,
      local_on,
      local_time: time.slice(0, 5),
      capacity: PLACES,
      state: when === 'past' ? 'finished' : 'open',
    });
    staff.run(ids.session_id, person(place * 20 + (slot % 20)));
  };
}

interface Held {
  readonly place: number;
  readonly slot: number;
  readonly starts: number;
  readonly when: 'past' | 'today' | 'later';
  readonly booked: number;
}

/** Two years of classes, those in two hours, and the two weeks that come. */
function* schedule(size: Size, now: number): Generator<Held> {
  const midnight = Math.floor(now / DAY) * DAY;
  for (let day = -size.days; day <= 14; day += 1) {
    for (let one = 0; one < size.studios * size.classesADay; one += 1) {
      const [place, slot] = [one % size.studios, Math.floor(one / size.studios)];
      const starts = midnight + day * DAY + (11 * 60 + ((slot * 20) % 720)) * 60_000;
      if (day < 0) {
        yield { place, slot, starts, when: 'past', booked: size.came };
      } else if (day > 0) {
        yield { place, slot, starts, when: 'later', booked: PLACES / 4 };
      }
    }
  }
  const soon = Math.ceil(now / 3_600_000) * 3_600_000 + 2 * 3_600_000;
  for (let slot = 0; slot < TODAY_CLASSES; slot += 1) {
    yield { place: 0, slot, starts: soon, when: 'today', booked: PLACES };
  }
}

/** The one that is there, and more like it. */
function makeStudios(db: DatabaseSync, size: Size, model: Model): readonly string[] {
  const more = like(db, 'studios', `studio_id = '${model.studio_id}'`, [
    ...['studio_id', 'slug', 'name'],
  ]);
  const places = [model.studio_id];
  for (let one = 1; one < size.studios; one += 1) {
    more({ studio_id: studio(one), slug: `studio-${String(one)}`, name: `Studio ${String(one)}` });
    places.push(studio(one));
  }
  return places;
}

/** Everyone has signed in before, in a browser that is still open. */
function letIn(db: DatabaseSync, size: Size, now: number): void {
  const browser = db.prepare(
    `INSERT INTO auth_sessions (auth_session_id, person_id, token_hash, client, strength, created_at,
       last_seen_at, expires_at) VALUES (?, ?, ?, 'web', 'email_code', ?, ?, ?)`,
  );
  for (let number = 0; number < size.people; number += 1) {
    const hash = createHash('sha256').update(secretOf(number)).digest('base64url');
    browser.run(id('aus', number + 1), person(number), hash, now, now, now + 90 * DAY);
  }
}
