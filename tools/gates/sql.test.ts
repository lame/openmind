import { readdirSync, readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import {
  apart,
  asTable,
  listOf,
  notAsListed,
  numbered,
  Postgres,
  type Refusal,
  stepFiles,
} from './sql.ts';

const shared = (sqlite: string) => ({
  place: 'repos::pay::owed',
  sqlite,
  postgres: null,
  is_step: false,
});
const reasons = (refusals: readonly Refusal[]) => refusals.map(({ reason }) => reason);

describe('what is changed before PostgreSQL gets it', () => {
  it('numbers the placeholders, and none in a comment or in quotes', () => {
    const { sql, values } = numbered("SELECT '?', ?, ?4, ? -- is it?\n, ?1");
    expect(sql).toBe("SELECT '?', $1, $4, $5 -- is it?\n, $1");
    expect(values).toBe(5);
  });

  it('takes a file apart, and leaves a trigger whole', () => {
    const script = `-- One; two. /* it's; */
CREATE TABLE a (b TEXT DEFAULT ';');
CREATE TRIGGER c BEFORE INSERT ON a BEGIN SELECT CASE 1 WHEN 1 THEN 2 END; SELECT 2; END;
/* it's; */ DROP TABLE a;
-- The end.`;
    expect(apart(script)).toEqual([
      "CREATE TABLE a (b TEXT DEFAULT ';')",
      'CREATE TRIGGER c BEFORE INSERT ON a BEGIN SELECT CASE 1 WHEN 1 THEN 2 END; SELECT 2; END',
      'DROP TABLE a',
    ]);
  });

  it('calls a whole number by its name there', () => {
    expect(
      asTable("CREATE TABLE a (b INTEGER, d int CHECK (c <> 'INTEGER'))\nSTRICT, WITHOUT ROWID"),
    ).toBe("CREATE TABLE a (b BIGINT, d BIGINT CHECK (c <> 'INTEGER'))");
  });
});

describe('a PostgreSQL', () => {
  let postgres: Postgres;
  beforeAll(async () => {
    postgres = await Postgres.start();
    const table = 'CREATE TABLE a (b INTEGER PRIMARY KEY, c TEXT) STRICT;';
    expect(await postgres.refusedSteps([{ name: '0001_a.sql', sql: table }])).toEqual([]);
  }, 30_000);
  afterAll(() => postgres.stop());

  it.each([
    'SELECT b FROM a WHERE c = ? AND b > ?2',
    'INSERT INTO a (b, c) VALUES (?, ?) ON CONFLICT (b) DO UPDATE SET c = excluded.c',
    "SELECT 'json_each' -- json_each",
    "/* it's */ SELECT b FROM a WHERE c = ?",
    'ALTER TABLE a ADD COLUMN d INTEGER',
    'DROP TABLE IF EXISTS a',
    'SELECT CAST(? AS BIGINT) + 1 AS n',
  ])('takes what both understand: %s', async (sql) => {
    expect(await postgres.refusedStatements([shared(sql)])).toEqual([]);
  });

  it.each([
    ['INSERT OR IGNORE INTO a (b) VALUES (?)', /syntax error at or near "OR"/],
    ['SELECT rowid FROM a', /column "rowid" does not exist/],
    ["SELECT strftime('%Y', c) FROM a", /function strftime/],
    ['SELECT b FROM a INDEXED BY d WHERE c = ?', /syntax error/],
    ['SELECT b FROM a WHERE c IN (SELECT value FROM json_each(?))', /json_each takes no list/],
    ['SELECT CAST(c AS INTEGER) AS n FROM a', /INTEGER has only 32 bits/],
    ['select cast(c as int) AS n from a', /INTEGER has only 32 bits/],
    ['insert or ignore into a (b) values (?)', /syntax error/],
    ['SELECT ? + 1 AS n', /value 1 would have only 32 bits/],
    ['DELETE FROM a; DELETE FROM nowhere', /relation "nowhere" does not exist/],
  ])('refuses %s', async (sql, reason) => {
    const refused = await postgres.refusedStatements([shared(sql)]);
    expect(reasons(refused)).toEqual([expect.stringMatching(reason)]);
  });

  it('reads the second text where there is one', async () => {
    const sqlite = 'INSERT OR IGNORE INTO a (b) VALUES (?)';
    const second = (postgres: string) => [{ place: 'add', sqlite, postgres, is_step: false }];
    const good = second('INSERT INTO a (b) VALUES (?) ON CONFLICT DO NOTHING');
    expect(await postgres.refusedStatements(good)).toEqual([]);
    const wrong = await postgres.refusedStatements(second('INSERT INTO a (d) VALUES (?)'));
    expect(reasons(wrong)).toEqual([expect.stringMatching(/column "d"/)]);
    const small = await postgres.refusedStatements(
      second('INSERT INTO a (b) VALUES (CAST(? AS INTEGER))'),
    );
    expect(reasons(small)).toEqual([expect.stringMatching(/only 32 bits/)]);
    const short = await postgres.refusedStatements(second('INSERT INTO a (b) VALUES (1)'));
    expect(reasons(short)).toEqual(['the two texts take a different number of values']);
  });

  it('refuses a step that only SQLite understands, unless a file for PostgreSQL is beside it', async () => {
    const step = { name: '0002_d.sql', sql: 'CREATE TABLE d (e TEXT COLLATE NOCASE) STRICT;' };
    const second = { name: '0002_d.postgres.sql', sql: 'CREATE TABLE d2 (e TEXT);' };
    expect(await postgres.refusedSteps([second, step])).toEqual([]);
    expect(reasons(await postgres.refusedSteps([step]))).toEqual([
      expect.stringMatching(/collation "nocase"/),
    ]);
    // The table is there all the same, so what comes after it is not refused because of it.
    expect(await postgres.refusedStatements([shared('SELECT e FROM d')])).toEqual([]);
    expect(reasons(await postgres.refusedSteps([{ ...second, sql: '' }]))).toEqual([
      'no step beside it',
    ]);
  });
});

describe('the list of what is known', () => {
  const known: Refusal = { place: 'a', mark: '0123456789ab', reason: 'no | such', text: 'SELECT' };
  const other = { ...known, place: 'b', mark: 'ba9876543210' };

  it('lets through what is on it, and nothing else', () => {
    const list = listOf([known]);
    expect(notAsListed([{ ...known, place: 'moved' }], list, 1)).toEqual([]);
    expect(notAsListed([known, other], list, 1)).toEqual([
      'b: PostgreSQL refuses this: no | such\nSELECT',
    ]);
  });

  it('counts a copy of a listed statement as a new one', () => {
    const copy = { ...known, place: 'copy' };
    expect(notAsListed([known, copy], listOf([known]), 1)).toEqual([
      expect.stringMatching(/^copy: PostgreSQL refuses/),
    ]);
    expect(notAsListed([known], listOf([known, copy]), 2)).toEqual([
      expect.stringMatching(/Take out this line: copy/),
    ]);
  });

  it('only gets shorter', () => {
    const list = listOf([known, other]);
    expect(notAsListed([known], list, 2)).toEqual([expect.stringMatching(/Take out this line: b/)]);
    expect(notAsListed([known, other], list, 1)).toEqual(['the list has 2 lines, and MOST says 1']);
  });
});

it('names the kind of database once in `crates/api`', () => {
  const folder = 'crates/api/src';
  const naming = readdirSync(folder).filter((name) =>
    readFileSync(`${folder}/${name}`, 'utf8').includes('DurableDatabase'),
  );
  expect(naming).toEqual(['records.rs']);
});

it('takes only the SQL files for steps, in their order', () => {
  expect(stepFiles(['released.txt', '0002_b.sql', '0001_a.sql'])).toEqual([
    '0001_a.sql',
    '0002_b.sql',
  ]);
});
