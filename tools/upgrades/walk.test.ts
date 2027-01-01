import { readFileSync } from 'node:fs';
import { DatabaseSync } from 'node:sqlite';
import { expect, it } from 'vitest';
import { risksIn } from '../gates/steps.ts';
import { DATABASES, stepsIn } from './steps.ts';
import { walk } from './walk.ts';

const ROWS = 5;
/** It looks for rows that fit into each table, which takes seconds, and more beside all other tests. */
const LONG = { timeout: 60_000 };

// Whatever release a company comes from, each step meets tables that have rows. What a step throws away
// is found here by counting, also where it is not in its words: a deleted row can take others with it.
it.each(DATABASES)('every step of $what passes in a full database', LONG, ({ list }) => {
  const steps = stepsIn(list);
  const listed = [...readFileSync(list, 'utf8').matchAll(/\n    Migration \{/g)];
  expect(steps).toHaveLength(listed.length);

  const database = new DatabaseSync(':memory:');
  const walked = walk(database, steps, { sizes: () => ROWS, clock: () => 0 });
  const risks = risksIn(steps);
  const unsaid = walked.flatMap(({ step, emptied }) =>
    emptied
      .filter((table) => !risks.some(({ place, what }) => place === step.path && what === table))
      .map((table) => `${step.path} empties ${table}`),
  );
  expect(unsaid).toEqual([]);
  database.close();
});

// To take a row away, SQLite looks for others that point to it. Without an index that is the whole table for
// each row, so dropping a table of 100,000 rows, as a restore does, would take minutes.
it.each(DATABASES)('a table of $what that points to itself has an index for it', ({ list }) => {
  const database = new DatabaseSync(':memory:');
  for (const { sql } of stepsIn(list)) {
    database.exec(sql);
  }
  const slow = database
    .prepare(
      `SELECT tables.name || '.' || links."from" AS link
       FROM sqlite_master tables, pragma_foreign_key_list(tables.name) links
       WHERE tables.type = 'table' AND links."table" = tables.name AND NOT EXISTS (
         SELECT 1 FROM pragma_index_list(tables.name) indexes, pragma_index_info(indexes.name) columns
         WHERE columns.seqno = 0 AND columns.name = links."from")`,
    )
    .all();
  expect(slow.map(({ link }) => link)).toEqual([]);
  database.close();
});

it('says which step fails, and which one loses rows that hang on others', () => {
  const step = (name: string, sql: string) => ({ path: `${name}.sql`, name, sql });
  const first = step(
    'first',
    `CREATE TABLE a (id INTEGER PRIMARY KEY, name TEXT NOT NULL) STRICT;
     CREATE TABLE b (id INTEGER PRIMARY KEY, a INTEGER NOT NULL REFERENCES a (id) ON DELETE CASCADE) STRICT;`,
  );
  const go = (sql: string) =>
    walk(new DatabaseSync(':memory:'), [first, step('second', sql)], {
      sizes: () => ROWS,
      clock: () => 0,
    });
  expect(go('DELETE FROM a;')[1]?.emptied).toEqual(['a', 'b']);
  expect(() => go('ALTER TABLE a ADD COLUMN c TEXT NOT NULL;')).toThrow(
    /^second\.sql fails in a database with rows/,
  );
});
