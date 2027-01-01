import { DatabaseSync } from 'node:sqlite';
import { LARGE } from '../upgrades/large.ts';
import { apart, type Statement, type Step } from './sql.ts';

// Which statements read all of a table that grows with the years, or a large part of it. Nobody can book
// meanwhile: docs/design/32-slow-work.md. SQLite says how it would read, so nothing has to run.

/** One way of reading, such as `repos::orders::owed | orders | scan`. */
export type LongRead = string;

/** So many rows have the same value here that looking for it is no better than reading everything. */
const FEW_VALUES = new Set([
  'channel',
  'import_id',
  'kind',
  'merchant_id',
  'part',
  'purpose',
  'source',
  'state',
  'studio_id',
]);
/** A restore replaces the whole company, which stands still for it. */
const STANDS_STILL = 'replace::';

// A word after the name of a table is another name for it, if it is none of these.
const NAMED =
  /\b(?:from|join|update|into)\s+(\w+)(?:\s+(?:as\s+)?(?!(?:as|cross|group|inner|join|left|limit|natural|not|on|order|set|union|using|where)\b)(\w+))?|,\s*(\w+)\s+as\s+(\w+)/gi;
const READ = /^(SCAN|SEARCH) (\w+)(.*)$/;

export class Plans {
  private readonly database = new DatabaseSync(':memory:');

  constructor(steps: readonly Step[]) {
    for (const { sql } of steps) {
      this.database.exec(sql);
    }
  }

  close(): void {
    this.database.close();
  }

  longReads(statements: readonly Statement[]): readonly LongRead[] {
    const found = statements
      .filter(({ place }) => !place.startsWith(STANDS_STILL))
      .flatMap(({ place, sqlite }) =>
        apart(sqlite)
          .filter((sql) => !/^(?:CREATE|ALTER|DROP|PRAGMA)\b/i.test(sql))
          .flatMap((sql) => this.readsOf(sql))
          .map((read) => `${place} | ${read}`),
      );
    return [...new Set(found)].sort();
  }

  private readsOf(sql: string): readonly string[] {
    const tables = tablesIn(sql);
    const plan = this.database.prepare(`EXPLAIN QUERY PLAN ${sql}`).all();
    return plan.flatMap(({ detail }) => {
      const [, way, name = '', rest = ''] = READ.exec(String(detail)) ?? [];
      const table = tables.get(name.toLowerCase());
      const how = way === undefined ? null : longWay(way, rest);
      return table === undefined || how === null ? [] : [`${table} | ${how}`];
    });
  }
}

/** The large tables of a statement, by the names it gives them. */
function tablesIn(sql: string): ReadonlyMap<string, string> {
  const tables = new Map<string, string>();
  for (const [, first, firstName, second, secondName] of sql.toLowerCase().matchAll(NAMED)) {
    const table = first ?? second ?? '';
    if (Object.hasOwn(LARGE, table)) {
      tables.set(table, table);
      tables.set(firstName ?? secondName ?? table, table);
    }
  }
  return tables;
}

/** `null` where only a few rows are read. */
function longWay(way: string, rest: string): string | null {
  if (way === 'SCAN') {
    const index = /\bINDEX (\w+)/.exec(rest)?.[1];
    return index === undefined ? 'scan' : `scan of ${index}`;
  }
  const looksFor = /\((.*)\)$/.exec(rest)?.[1];
  const columns = looksFor?.split(' AND ') ?? [];
  const isLong = columns.every((column) => FEW_VALUES.has(column.replace(/[=<>]+\?$/, '')));
  return looksFor !== undefined && isLong ? looksFor : null;
}

/** Compares with the list, in both directions. */
export function notInList(
  reads: readonly LongRead[],
  list: string,
  most: number,
): readonly string[] {
  const listed = list.split('\n').filter((line) => line !== '' && !line.startsWith('#'));
  const known = new Set(listed);
  const found = new Set(reads);
  return [
    ...reads
      .filter((read) => !known.has(read))
      .map((read) => `${read}: reads a large table. Use an index, or a part at a time`),
    ...listed
      .filter((line) => !found.has(line))
      .map((line) => `${line}: is short now. Take the line out of the list`),
    ...(listed.length > most
      ? [`the list has ${listed.length} lines, and at most ${most} may be`]
      : []),
  ];
}
