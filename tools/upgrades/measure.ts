// How long each step holds a full database: docs/design/03-data-model.md, "Changing the schema".
// By hand: npm run load:upgrade -- 0.1     a tenth of the largest database, in about a minute
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { LARGE } from './large.ts';
import { DATABASES, stepsIn } from './steps.ts';
import { walk } from './walk.ts';

/** What a later step might do to a large table. Nothing of it is kept. */
const EXAMPLES = [
  'ALTER TABLE bookings ADD COLUMN example TEXT',
  'ALTER TABLE bookings ADD COLUMN example INTEGER NOT NULL DEFAULT 0 CHECK (example IN (0, 1))',
  'ALTER TABLE events ADD COLUMN example TEXT',
  'ALTER TABLE bookings DROP COLUMN spot',
  'CREATE INDEX example ON bookings (version)',
  'CREATE INDEX example ON bookings (person_id, booking_id)',
  'CREATE INDEX example ON events (event_json)',
  'UPDATE bookings SET version = version + 1',
  'CREATE TABLE example AS SELECT * FROM bookings',
  'DROP TABLE booking_news',
];

const say = (ms: number, what: string) => {
  console.log(`${ms.toFixed(0).padStart(8)} ms  ${what}`);
};

const share = Number(process.argv[2] ?? '0.1');
const from = Number(process.argv[3] ?? '0');
const folder = mkdtempSync(join(tmpdir(), 'openmind-upgrade-'));
const file = join(folder, 'company.sqlite');
const database = new DatabaseSync(file);
// As in the runtime of Cloudflare, but for the disk.
database.exec('PRAGMA journal_mode = WAL; PRAGMA synchronous = NORMAL');
try {
  const walked = walk(database, stepsIn(DATABASES[0].list), {
    sizes: (table) => Math.ceil((LARGE[table] ?? 50 / share) * share),
    clock: () => performance.now(),
    from,
    hear: ({ step, ms }) => {
      if (ms >= 10) {
        say(ms, step.path);
      }
    },
  });
  const all = walked.reduce((sum, { ms }) => sum + ms, 0);
  const size = statSync(file).size / 1e6;
  say(all, `all ${String(walked.length)} steps, in a database of ${size.toFixed(0)} MB`);
  for (const example of EXAMPLES) {
    const began = performance.now();
    let fault = '';
    database.exec('BEGIN');
    try {
      database.exec(example);
    } catch (error) {
      fault = `  (${String(error)})`;
    }
    say(performance.now() - began, `${example}${fault}`);
    database.exec('ROLLBACK');
  }
} finally {
  database.close();
  rmSync(folder, { recursive: true });
}
