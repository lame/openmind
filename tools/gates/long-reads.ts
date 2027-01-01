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
  'product_id',
  'purpose',
  'source',
  'state',
  'studio_id',
]);
/** A restore replaces the whole company, which stands still for it. The second only adds up the books for it. */
const STANDS_STILL = ['replace::', 'repos::books::compare_accounts'];

// A word after the name of a table is another name for it, if it is none of these.
const NAMED =
  /\b(?:from|join|update|into)\s+(\w+)(?:\s+(?:as\s+)?(?!(?:as|cross|from|group|inner|into|join|left|limit|natural|not|on|order|set|union|update|using|where)\b)(\w+))?|,\s*(\w+)(?:\s+(?:as\s+)?(?!(?:as|cross|from|group|inner|into|join|left|limit|natural|not|on|order|set|union|update|using|where)\b)(\w+))?/gi;
const READ = /^(SCAN|SEARCH) (\w+)(.*)$/;

export class Plans {
  private readonly database = new DatabaseSync(':memory:');

  /** To which table each index belongs. */
  private readonly owners: ReadonlyMap<string, string>;

  constructor(steps: readonly Step[]) {
    for (const { sql } of steps) {
      this.database.exec(sql);
    }
    const indexes = this.database.prepare(
      "SELECT name, tbl_name FROM sqlite_master WHERE type = 'index'",
    );
    this.owners = new Map(
      indexes.all().map((row) => [String(row['name']), String(row['tbl_name'])]),
    );
  }

  close(): void {
    this.database.close();
  }

  longReads(statements: readonly Statement[]): readonly LongRead[] {
    const found = statements
      .filter(({ place }) => !STANDS_STILL.some((one) => place.startsWith(one)))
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
      const table = this.tableOf(name, rest, tables);
      const how = way === undefined ? null : longWay(way, rest);
      return table === undefined || how === null ? [] : [`${table} | ${how}`];
    });
  }

  /** Where two have the same name in a statement, the index tells which it is. */
  private tableOf(name: string, rest: string, tables: ReadonlyMap<string, string>) {
    const index = /\bINDEX (\w+)/.exec(rest)?.[1] ?? '';
    const owner = this.owners.get(index) ?? tables.get(name.toLowerCase());
    return owner !== undefined && Object.hasOwn(LARGE, owner) ? owner : undefined;
  }
}

/**
 * The large tables of a statement, by the names it gives them. If one name stands for two things in a
 * statement, it may be taken for the large one. Then give it another name.
 */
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
  // It makes an index for this one time, and reads everything for it.
  if (rest.includes('AUTOMATIC')) {
    return 'scan for an index';
  }
  const looksFor = /\((.*)\)$/.exec(rest)?.[1];
  const columns = looksFor?.split(' AND ') ?? [];
  const isLong = columns.every((column) => FEW_VALUES.has(column.replace(/[=<>]+\?$/, '')));
  return looksFor !== undefined && isLong ? looksFor : null;
}

/**
 * Whether it reads everything through an index, and which, differs between the versions of SQLite that
 * Node brings. It reads everything either way.
 */
const inAnyVersion = (read: LongRead): LongRead => read.replace(/ \| scan of \w+$/, ' | scan');

function grouped(lines: readonly string[]): ReadonlyMap<string, readonly string[]> {
  const groups = new Map<string, string[]>();
  for (const line of lines) {
    const form = inAnyVersion(line);
    const group = groups.get(form);
    if (group === undefined) {
      groups.set(form, [line]);
    } else {
      group.push(line);
    }
  }
  return groups;
}

/** What is left on each side after exact matches pair first. */
function unpaired(
  reads: readonly string[],
  lines: readonly string[],
): { readonly reads: readonly string[]; readonly lines: readonly string[] } {
  const rest = [...reads];
  const left: string[] = [];
  for (const line of lines) {
    const at = rest.indexOf(line);
    if (at === -1) {
      left.push(line);
    } else {
      rest.splice(at, 1);
    }
  }
  if (rest.length > left.length) {
    return { reads: rest.slice(left.length), lines: [] };
  }
  if (left.length > rest.length) {
    return { reads: [], lines: left.slice(rest.length) };
  }
  return { reads: [], lines: [] };
}

/** Compares with the list, in both directions. */
export function notInList(
  reads: readonly LongRead[],
  list: string,
  most: number,
): readonly string[] {
  const listed = list.split('\n').filter((line) => line !== '' && !line.startsWith('#'));
  const found = grouped(reads);
  const known = grouped(listed);
  const extra: string[] = [];
  const gone: string[] = [];
  for (const form of new Set([...found.keys(), ...known.keys()])) {
    const diff = unpaired(found.get(form) ?? [], known.get(form) ?? []);
    extra.push(...diff.reads);
    gone.push(...diff.lines);
  }
  return [
    ...extra.map((read) => `${read}: reads a large table. Use an index, or a part at a time`),
    ...gone.map((line) => `${line}: is short now. Take the line out of the list`),
    ...(listed.length > most
      ? [`the list has ${listed.length} lines, and at most ${most} may be`]
      : []),
  ];
}
