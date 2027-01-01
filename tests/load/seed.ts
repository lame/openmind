import { DatabaseSync } from 'node:sqlite';

const PEOPLE = 100_000;
const STUDIOS = 10;
const CLASSES_A_DAY = 20;
const DAYS = 60;
const EVENTS = 300_000;
const DAY = 86_400_000;

const id = (prefix: string, number: number) => `${prefix}_${String(number).padStart(26, '0')}`;
export const person = (number: number): string => id('per', number + 1);
export const studio = (number: number): string => id('stu', number + 1);
export const PEOPLE_SEEDED = PEOPLE;
export const STUDIOS_SEEDED = STUDIOS;
export const SESSIONS_SEEDED = STUDIOS * CLASSES_A_DAY * DAYS;

const STARTS = ['An', 'Be', 'Ca', 'Do', 'El', 'Fa', 'Gi', 'Ho', 'Is', 'Jo', 'Ka', 'Lu', 'Ma', 'No'];
const MIDDLES = ['ra', 'li', 'mo', 'ne', 'su', 'ti', 'vi', 'za', 'be', 'do', 'ga', 'ka'];
const ENDS = ['n', 'na', 'ra', 'lo', 's', 'ta', 'ni', 'x', 'mi', 'ro'];

const pick = (from: readonly string[], number: number): string => from[number % from.length] ?? '';
/** Made-up names, about 1,700 of each kind. */
export const name = (number: number): string =>
  pick(STARTS, number) +
  pick(MIDDLES, Math.floor(number / 14)) +
  pick(ENDS, Math.floor(number / 168));
const family = (number: number): string => name(number * 7 + Math.floor(number / 1_680));

export const isStudio = (file: string): boolean => {
  const db = new DatabaseSync(file);
  const found = db.prepare("SELECT 1 FROM sqlite_schema WHERE name = 'effects'").get();
  const isIt = found !== undefined && db.prepare('SELECT 1 FROM company').get() !== undefined;
  db.close();
  return isIt;
};

/** Fills the database of a new studio, while its server is stopped. */
export function seed(file: string, now: number): void {
  const db = new DatabaseSync(file);
  db.exec('BEGIN');
  // So that nothing of this is written into the list of changes. The copy for reports begins anew.
  db.exec('DELETE FROM _ledger_readers');
  seedPeople(db, now, PEOPLE);
  seedClasses(db, now);
  seedEvents(db, now);
  db.exec('COMMIT');
  db.close();
}

/** Where the import goes: a second owner in the same company, who is not open yet. */
export const NEW_STUDIO = id('stu', 1_000);

/**
 * Opens the studios that are there, and adds the one that moves here. An import asks for the second
 * step of the sign-in with each piece of work, and nobody sits here to give it.
 */
export function addNewcomer(file: string, now: number): void {
  const db = new DatabaseSync(file);
  const other = id('mer', 1_000);
  db.exec(`UPDATE merchants SET state = 'live', live_from_at = ${String(now)};
    INSERT INTO merchants SELECT '${other}', 'Bay', currency, time_zone, tax_mode, 'setup', NULL,
      created_at FROM merchants LIMIT 1;
    UPDATE auth_sessions SET strong_until = ${String(now + DAY)};
    INSERT INTO studios SELECT '${NEW_STUDIO}', style, '${other}', 'bay', 'Bay', time_zone, locale,
      policy_json, 'open', created_at, 1 FROM studios LIMIT 1;`);
  db.close();
}

/** People with an email address, a phone number and the words they are found by. */
export function seedPeople(
  db: DatabaseSync,
  now: number,
  count: number,
  idOf: (prefix: string, number: number) => string = id,
): void {
  const people = db.prepare(
    `INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
     VALUES (?, ?, ?, 'active', ?, ?)`,
  );
  const contact = db.prepare(
    `INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
     VALUES (?, ?, ?, ?, 0, 1)`,
  );
  const word = db.prepare('INSERT OR IGNORE INTO person_words (word, person_id) VALUES (?, ?)');
  for (let number = 0; number < count; number += 1) {
    const key = idOf('per', number + 1);
    const [given, last] = [name(number), family(number)];
    const email = `${given}.${last}.${String(number)}@example.com`.toLowerCase();
    const phone = `1555${String(number).padStart(7, '0')}`;
    people.run(key, given, last, now, now);
    contact.run(idOf('cnt', number * 2 + 1), key, 'email', email);
    contact.run(idOf('cnt', number * 2 + 2), key, 'phone', `+${phone}`);
    const words = [given.toLowerCase(), last.toLowerCase(), email, phone, phone.slice(-7)];
    for (const one of [...words, phone.slice(-4)]) {
      word.run(one, key);
    }
  }
}

function seedClasses(db: DatabaseSync, now: number): void {
  const place = db.prepare(
    `INSERT INTO studios SELECT ?, style, merchant_id, ?, ?, 'UTC', locale, policy_json, 'open',
       created_at, 1 FROM studios LIMIT 1`,
  );
  db.exec(
    `INSERT INTO services VALUES ('${id('svc', 1)}', 'class', 'flow',
       '{"en":{"name":"Morning flow","summary":"","description":""}}', 60, 12, 'in_person', NULL, NULL, 1)`,
  );
  const session = db.prepare(
    `INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on,
       local_time, capacity, state, place, version)
     VALUES (?, '${id('svc', 1)}', ?, ?, ?, ?, ?, 12, 'open', 'studio', 1)`,
  );
  const staff = db.prepare("INSERT INTO session_staff VALUES (?, ?, 'lead', NULL)");
  const role = db.prepare(
    `INSERT INTO role_grants (role_grant_id, person_id, role, studio_id, granted_at)
     VALUES (?, ?, 'instructor', ?, 0)`,
  );
  const taken = db.prepare(
    "INSERT INTO allocations VALUES (?, 'person', ?, ?, ?, 'session', ?, NULL)",
  );
  const today = Math.floor(now / DAY) * DAY;
  for (let one = 0; one < STUDIOS; one += 1) {
    place.run(studio(one), `studio-${String(one)}`, `Studio ${String(one)}`);
    for (let teacher = one * 10; teacher < one * 10 + 10; teacher += 1) {
      role.run(id('rol', teacher + 1), person(teacher), studio(one));
    }
  }
  for (let number = 0; number < SESSIONS_SEEDED; number += 1) {
    const place_number = number % STUDIOS;
    const slot = Math.floor(number / STUDIOS) % CLASSES_A_DAY;
    const day = Math.floor(number / STUDIOS / CLASSES_A_DAY);
    const starts = today + day * DAY + (6 * 60 + slot * 45) * 60_000;
    const [on, time = ''] = new Date(starts).toISOString().split('T');
    const key = id('ses', number + 1);
    const teacher = person(place_number * 10 + (slot % 10));
    session.run(key, studio(place_number), starts, starts + 3_600_000, on ?? '', time.slice(0, 5));
    staff.run(key, teacher);
    taken.run(id('all', number + 1), teacher, starts, starts + 3_600_000, key);
  }
}

/** A year of what happened, which only makes the database large. */
function seedEvents(db: DatabaseSync, now: number): void {
  const event = db.prepare(
    `INSERT INTO events (kind, subject_kind, subject_id, actor_kind, actor_id, event_json, at)
     VALUES ('PersonChanged', 'person', ?, 'person', ?, ?, ?)`,
  );
  for (let number = 0; number < EVENTS; number += 1) {
    const key = person((number * 37) % PEOPLE);
    event.run(key, key, JSON.stringify({ person: key, v: 1 }), now - (EVENTS - number) * 100_000);
  }
}
