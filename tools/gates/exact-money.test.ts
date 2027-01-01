import { expect, it } from 'vitest';
import { inexactMoney } from './exact-money.ts';
import { trackedFiles } from './files.ts';

const file = (path: string, text: string) => ({ path, text, bytes: text.length });
const rust = (text: string, path = 'crates/core/src/made_up.rs') =>
  inexactMoney([file(path, text)]);
const sql = (text: string) => inexactMoney([file('crates/store/migrations/9999.sql', text)]);

it('finds nothing in this repository', () => {
  expect(inexactMoney(trackedFiles())).toEqual([]);
  // It reads every file, next to all the other jobs of a commit.
}, 30_000);

it.each([
  'let share: f64 = 0.5;',
  'fn read(text: &str) -> Option<f32> {',
  'pub price_cents: i64,',
  'pub price_cents: Option<i64>,',
  'pub price_cents: Vec<i64>,',
  'pub amount: i64,',
  'pub price: Option<u64>,',
  '"SELECT avg(amount_cents) AS n FROM payments"',
  '"SELECT round(sum(amount_cents) * share) AS n FROM payments"',
  '"SELECT printf(\'%.2f\', amount_cents / 100.0) AS name FROM prices"',
  '"SELECT CAST(amount_cents AS REAL) AS n FROM prices"',
  '"SELECT CAST(amount_cents AS FLOAT) AS n FROM prices"',
  '"SELECT 0.5 * amount_cents AS n FROM prices"',
  '"SELECT amount_cents * .5 AS n FROM prices"',
  '"SELECT amount_cents * 1e-2 AS n FROM prices"',
  '"SELECT avg(coalesce(tip, 0) + amount_cents) AS n FROM prices"',
])('refuses in Rust: %s', (line) => {
  expect(rust(`// The first line.\n${line}\n`)).toEqual([
    expect.stringMatching(/^crates\/core\/src\/made_up\.rs:2: /),
  ]);
});

it.each([
  'pub price: Cents,',
  'pub amount: u64,',
  'pub price_cents: Option<Cents>,',
  '// An f64 would lose a cent here.',
  '/* An f64 would lose a cent here. */',
  'let version = "1.2.3";',
  'fn total(price_cents: Cents) -> Cents {',
  'let all = total(&row.price_cents);',
  'let (quote, text) = (\'"\', "a // no comment");',
  'let address = "https://192.0.2.1/24";',
  '"SELECT sum(amount_cents) / 100 AS n FROM payments"',
])('takes in Rust: %s', (line) => {
  expect(rust(line)).toEqual([]);
});

it('leaves statistics their numbers with parts, by name of the file', () => {
  expect(rust('let chance: f64 = 0.95;', 'crates/core/src/measure/judge.rs')).toEqual([]);
});

const table = (column: string, end = ') STRICT;') =>
  `CREATE TABLE made_up (\n  ${column}\n${end}\n`;

it('takes a strict table with whole amounts', () => {
  expect(sql(table('price_cents INTEGER NOT NULL'))).toEqual([]);
  expect(sql(table('price_cents INTEGER NOT NULL', ') WITHOUT ROWID, STRICT;'))).toEqual([]);
});

it.each(['share REAL NOT NULL', 'price_cents TEXT NOT NULL', 'price_cents NUMERIC'])(
  'refuses the column: %s',
  (column) => {
    expect(sql(table(column))).not.toEqual([]);
  },
);

it('refuses a table that is not strict, unless the migration drops it again', () => {
  const loose = table('price_cents INTEGER NOT NULL', ');');
  expect(sql(loose)).toEqual([expect.stringContaining('made_up is not STRICT')]);
  expect(sql(`${loose}DROP TABLE made_up;`)).toEqual([]);
});

it('sees an average over several lines, and says where it begins', () => {
  expect(rust('const A: &str = "\n  SELECT avg(\n amount_cents) FROM prices";')).toEqual([
    'crates/core/src/made_up.rs:2: this answers with parts',
  ]);
});

it.each([
  'ALTER TABLE a ADD COLUMN price_cents TEXT;',
  'DROP TABLE a;\nCREATE TABLE a (price_cents INTEGER);',
  '  create table a (price_cents INTEGER, tip_cents TEXT) STRICT;',
  'CREATE TABLE a (price_cents ANY) STRICT;',
])('refuses the migration: %s', (text) => {
  expect(sql(text)).toHaveLength(1);
});

it.each([
  'UPDATE a SET\n  price_cents = 5,\n  tip_cents = 6;',
  "CREATE TABLE a (price_cents INTEGER, look TEXT DEFAULT 'a;b') STRICT;",
  'ALTER TABLE a ADD COLUMN price_cents INTEGER CHECK (price_cents > 0);',
])('takes the migration: %s', (text) => {
  expect(sql(text)).toEqual([]);
});
