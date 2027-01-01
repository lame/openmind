import type { DatabaseSync, SQLInputValue } from 'node:sqlite';

export type Values = Record<string, SQLInputValue>;
export type Made = (changes: Values) => void;

const quoted = (value: SQLInputValue | undefined): string => {
  if (value === null || value === undefined) {
    return 'NULL';
  }
  if (typeof value === 'string') {
    return `'${value.replaceAll("'", "''")}'`;
  }
  if (typeof value === 'number' || typeof value === 'bigint') {
    return value.toString();
  }
  throw new Error('no table of ours holds bytes');
};

/**
 * Writes more rows like one that Openmind wrote itself, each with some columns of its own. So a new
 * column of a later release comes along, and what a booking leaves behind is as large as a real one.
 */
export function like(db: DatabaseSync, table: string, where: string, own: readonly string[]): Made {
  const row = db.prepare(`SELECT * FROM ${table} WHERE ${where}`).get();
  if (row === undefined) {
    throw new Error(`no row of ${table} where ${where}`);
  }
  const values = Object.keys(row).map((name) => (own.includes(name) ? '?' : quoted(row[name])));
  const insert = db.prepare(
    `INSERT INTO ${table} (${Object.keys(row).join(', ')}) VALUES (${values.join(', ')})`,
  );
  const order = Object.keys(row).filter((name) => own.includes(name));
  return (changes) => {
    insert.run(...order.map((name) => changes[name] ?? null));
  };
}

/** Writes all rows of one kind again, for other ids. `own` is for columns that no id decides. */
export type Traced = (ids: readonly string[], own: (row: number) => Values) => void;

/**
 * The rows of a table that one thing left behind, such as the events and answers of one booking. Each is
 * written again with the ids of another one, wherever in a text they stand.
 */
export function traced(
  db: DatabaseSync,
  from: { table: string; where: string; counted?: string },
  known: readonly string[],
): Traced {
  const rows = db.prepare(`SELECT * FROM ${from.table} WHERE ${from.where}`).all();
  const first = rows[0];
  if (first === undefined) {
    throw new Error(`nothing in ${from.table} where ${from.where}`);
  }
  // The database counts one column itself.
  const names = Object.keys(first).filter((name) => name !== from.counted);
  const insert = db.prepare(
    `INSERT INTO ${from.table} (${names.join(', ')}) VALUES (${names.map(() => '?').join(', ')})`,
  );
  const replaced = (value: SQLInputValue | undefined, ids: readonly string[]): SQLInputValue =>
    typeof value === 'string'
      ? known.reduce((text, one, place) => text.replaceAll(one, ids[place] ?? ''), value)
      : (value ?? null);
  return (ids, own) => {
    for (const [number, row] of rows.entries()) {
      const changes = own(number);
      insert.run(...names.map((name) => changes[name] ?? replaced(row[name], ids)));
    }
  };
}
