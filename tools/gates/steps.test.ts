import { describe, expect, it } from 'vitest';
import type { Step } from '../upgrades/steps.ts';
import {
  changedSteps,
  notWrittenDown,
  readableTooEarly,
  releasedList,
  risksIn,
  shorterThan,
  unlistedRisks,
} from './steps.ts';

const step = (name: string, sql: string): Step => ({ path: `${name}.sql`, name, sql });
const FIRST = step(
  'first',
  `CREATE TABLE bookings (a INTEGER, b TEXT) STRICT;
   CREATE TABLE studios (a INTEGER, b TEXT, d TEXT) STRICT;
   CREATE INDEX on_bookings ON bookings (a);
   CREATE UNIQUE INDEX one_name ON studios (d);
   CREATE VIEW seen AS SELECT 1 AS one;
   CREATE TABLE c0 (a INTEGER) STRICT;
   INSERT INTO studios (a) VALUES (1);`,
);

/** What a second step says about tables that are there: one line for each risk. */
const said = (sql: string) =>
  risksIn([FIRST, step('second', sql)]).map(({ place, kind, what }) => `${place} ${kind} ${what}`);

describe('what a step may do to a database in use', () => {
  it.each([
    ['DROP TABLE studios;', 'drops studios'],
    ['drop table if exists "studios";', 'drops studios'],
    ['ALTER TABLE studios DROP COLUMN b;', 'drops studios.b'],
    ['ALTER TABLE studios RENAME TO places;', 'renames studios'],
    ['ALTER TABLE studios RENAME COLUMN b TO c;', 'renames studios.b'],
    ['ALTER TABLE bookings ADD COLUMN c TEXT;', 'reads all of bookings'],
    ['CREATE INDEX more ON bookings (b);', 'reads all of bookings'],
    ['CREATE UNIQUE INDEX one ON studios (b);', 'may find two alike in studios'],
    ['UPDATE studios SET b = a;', 'changes rows of studios'],
    ['UPDATE OR IGNORE studios SET b = a;', 'changes rows of studios'],
    ['DELETE FROM studios WHERE a = 1;', 'deletes rows of studios'],
    [
      'INSERT INTO studios (a) VALUES (1) ON CONFLICT DO UPDATE SET b = 2;',
      'changes rows of studios',
    ],
    ['CREATE TABLE c AS SELECT a FROM bookings;', 'reads all of bookings'],
    [
      'CREATE TABLE c (a INTEGER) STRICT; INSERT INTO c SELECT a FROM bookings;',
      'reads all of bookings',
    ],
    ['VACUUM;', 'does something unknown: VACUUM'],
    ['DROP TABLE Studios;', 'drops studios'],
    ['DELETE FROM main.studios;', 'deletes rows of studios'],
    ['CREATE INDEX main.more ON "bookings" (b);', 'reads all of bookings'],
    [
      'CREATE TABLE c (a INTEGER); INSERT INTO c SELECT a FROM "bookings";',
      'reads all of bookings',
    ],
    [
      'CREATE TABLE c (a INTEGER UNIQUE); INSERT INTO c SELECT a FROM bookings WHERE true ON CONFLICT DO UPDATE SET a = 1;',
      'reads all of bookings',
    ],
    [
      'CREATE TABLE c (a INTEGER); INSERT OR REPLACE INTO c SELECT a FROM bookings;',
      'reads all of bookings',
    ],
    [
      'UPDATE c0 SET a = (SELECT count(*) FROM studios, bookings);',
      'changes rows of c0',
      'reads all of bookings',
    ],
    [
      'DELETE FROM c0 WHERE a IN (SELECT a FROM bookings);',
      'deletes rows of c0',
      'reads all of bookings',
    ],
    ['CREATE TABLE IF NOT EXISTS studios (a INTEGER); DROP TABLE studios;', 'drops studios'],
    ['CREATE TABLE z ("end" TEXT); DROP TABLE studios;', 'drops studios'],
    ['DROP INDEX one_name;', 'drops studios (d)'],
    ['DROP VIEW seen;', 'drops seen'],
    [
      'CREATE TABLE d (a INTEGER) STRICT; INSERT INTO d SELECT a FROM studios; DROP TABLE studios; ALTER TABLE d RENAME TO studios;',
      'drops studios',
      'drops studios (d)',
      'drops studios.b',
      'drops studios.d',
    ],
    ['DROP TABLE nobody;', 'fails: Error: no such table: nobody'],
    [
      "INSERT INTO studios (b) VALUES (strftime('%s'));",
      "comes out differently each time: strftime('%s')",
    ],
    ['WITH x AS (SELECT 1) DELETE FROM studios;', 'does something unknown: WITH x AS'],
    [
      'CREATE TABLE c (a INTEGER DEFAULT (unixepoch())) STRICT;',
      'comes out differently each time: unixepoch()',
    ],
    [
      'INSERT INTO studios (b) VALUES (hex(randomblob(8)));',
      'comes out differently each time: randomblob(',
    ],
    ["INSERT INTO studios (b) VALUES (date('now'));", "comes out differently each time: 'now'"],
  ])('sees %s', (sql, ...risks) => {
    expect(said(sql)).toEqual(risks.map((risk) => `second.sql ${risk}`));
  });

  it.each([
    'CREATE TABLE more (a INTEGER REFERENCES bookings (a)) STRICT; CREATE UNIQUE INDEX one ON more (a);',
    'ALTER TABLE studios ADD COLUMN c TEXT;',
    'CREATE INDEX few ON studios (b);',
    'DROP INDEX on_bookings;',
    'CREATE TABLE c (a INTEGER) STRICT; INSERT INTO c SELECT a FROM studios; UPDATE c SET a = 2;',
    'CREATE TRIGGER t AFTER INSERT ON bookings BEGIN DELETE FROM studios; UPDATE studios SET a = 1; END;',
    "-- DROP TABLE studios;\nINSERT INTO studios (b) VALUES ('DROP TABLE studios;');",
  ])('lets %s be', (sql) => {
    expect(said(sql)).toEqual([]);
  });

  it('wants a row for each risk, and no row without one', () => {
    const risks = risksIn([FIRST, step('second', 'DROP TABLE studios; DROP TABLE bookings;')]);
    const list = [
      '| `second.sql` | drops `studios` | Nobody ever wrote to it |',
      '| `second.sql` | drops `bookings` | |',
      '| `first.sql` | drops `studios` | It was so once |',
    ].join('\n');
    expect(unlistedRisks(risks, list)).toEqual([
      'second.sql drops bookings. See docs/risky-steps.md: take the safe way, or say there why not',
      'in docs/risky-steps.md, but no longer true: first.sql drops studios',
    ]);
  });
});

describe('the oldest step that a release must know', () => {
  const more = step('third', 'CREATE TABLE more (a INTEGER) STRICT;');

  it('covers the last step that took something away', () => {
    const steps = [FIRST, step('second', 'ALTER TABLE studios DROP COLUMN b;'), more];
    expect(readableTooEarly(steps, 1)).toEqual([
      'second.sql takes something away: READABLE_FROM has to be 2 or more',
    ]);
    expect(readableTooEarly(steps, 2)).toEqual([]);
  });

  it('does not count a table that is made anew with all that it had', () => {
    const anew = `CREATE TABLE new_one (a INTEGER, b TEXT, d TEXT UNIQUE) STRICT;
      INSERT INTO new_one SELECT * FROM studios; DROP TABLE studios;
      ALTER TABLE new_one RENAME TO studios;`;
    expect(readableTooEarly([FIRST, step('second', anew), more], 1)).toEqual([]);
    const without = anew.replace('b TEXT', 'c TEXT');
    expect(readableTooEarly([FIRST, step('second', without), more], 1)).toHaveLength(1);
  });
});

describe('a step that went out with a release', () => {
  const second = step('second', 'CREATE TABLE more (a INTEGER) STRICT;');
  const released = releasedList([FIRST, second]);

  it('stays as it was, in its place', () => {
    const third = step('third', 'CREATE TABLE third (a INTEGER) STRICT;');
    expect(changedSteps([FIRST, second, third], released)).toEqual([]);
    const other = [
      [FIRST, { ...second, sql: `${second.sql} ` }],
      [FIRST, third, second],
      [FIRST],
      [FIRST, { ...second, name: 'renamed' }],
    ];
    for (const steps of other) {
      expect(changedSteps(steps, released)).toEqual([
        'step 2, second, went out with a release: leave it as it was, and add a new one',
      ]);
    }
  });

  it('does not get lost when two lists are joined', () => {
    expect(shorterThan(released, releasedList([FIRST]))).toEqual([]);
    expect(shorterThan(releasedList([FIRST]), released)).toHaveLength(1);
  });

  it('is written down before the release is packed', () => {
    expect(notWrittenDown([FIRST, second], released)).toEqual([]);
    expect(notWrittenDown([FIRST, second], releasedList([FIRST]))).toEqual([
      'its newest steps are not in the list of those that went out',
    ]);
    expect(notWrittenDown([FIRST], released)).toHaveLength(1);
  });
});
