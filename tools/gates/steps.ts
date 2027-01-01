import { createHash } from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';
import { LARGE } from '../upgrades/large.ts';
import type { Step } from '../upgrades/steps.ts';
import { apart } from './sql.ts';

// What a step may do to a database that is in use: docs/design/03-data-model.md, "Changing the schema".

/** What can lose data, hold everyone up, make an upgrade fail, or stop an older release. */
export interface Risk {
  readonly place: string;
  readonly kind: string;
  readonly what: string;
}

type Kind = readonly [RegExp, (found: readonly string[], known: Known) => Said | null];
type Said = Omit<Risk, 'place'>;

/** Whether a table is there from an earlier step. */
interface Known {
  readonly isOld: (table: string) => boolean;
}

const starts = (words: string) => new RegExp(`^${words.replaceAll('NAME', '(\\w+)')}`);
const isLarge = (table: string) => Object.hasOwn(LARGE, table);
const ifOld = (kind: string): Kind[1] => {
  return ([table = ''], { isOld }) => (isOld(table) ? { kind, what: table } : null);
};

/** As SQLite reads it: small letters, no quotes around a name, nothing said twice. */
const plain = (statement: string) =>
  statement
    .replace(/'(?:[^']|'')*'/g, "''")
    .replace(/["`[](\w+)["`\]]/g, '$1')
    .replace(/\s+/g, ' ')
    .toLowerCase()
    .replace(/\bmain ?\. ?/g, '')
    .trim();

/** In this order: the first that fits says what a statement is. */
const KINDS: readonly Kind[] = [
  [starts('drop (?:table|view)(?: if exists)? NAME'), ifOld('drops')],
  [
    starts('alter table NAME drop(?: column)? NAME'),
    ([table = '', column = '']) => ({ kind: 'drops', what: `${table}.${column}` }),
  ],
  [starts('alter table NAME rename to NAME'), ifOld('renames')],
  [
    starts('alter table NAME rename(?: column)? NAME to'),
    ([table = '', column = '']) => ({ kind: 'renames', what: `${table}.${column}` }),
  ],
  [
    // SQLite reads the whole of a strict table to add a column, whatever the column is.
    starts('alter table NAME add'),
    ([table = '']) => (isLarge(table) ? { kind: 'reads all of', what: table } : null),
  ],
  [starts('create unique index(?: if not exists)? \\w+ on NAME'), ifOld('may find two alike in')],
  [starts('(?:update|replace into)(?: or \\w+)? NAME'), ifOld('changes rows of')],
  [starts('insert or replace into NAME'), ifOld('changes rows of')],
  [starts('delete from NAME'), ifOld('deletes rows of')],
  [starts('insert into NAME.* do update '), ifOld('changes rows of')],
  [starts('(?:insert into|create table|create index|create trigger|create view) '), () => null],
  // What is missing afterwards is found by looking.
  [starts('drop (?:index|trigger) '), () => null],
  [starts('pragma defer_foreign_keys = on$'), () => null],
];

/** A large table that is read, wherever its name stands. A trigger or a view reads nothing yet. */
function read(statement: string, { isOld }: Known): Said[] {
  if (/^(?:create (?:trigger|view)|drop|alter)\b/.test(statement)) {
    return [];
  }
  if (statement.startsWith('create table') && !/\bselect\b/.test(statement)) {
    return [];
  }
  // Rows that are added to a table are no reading of it.
  const rest = statement.replace(
    /^(?:insert(?: or \w+)?|replace) into \w+|^create table(?: if not exists)? \w+/,
    '',
  );
  const named = new Set(rest.match(/\w+/g));
  return [...named]
    .filter((table) => isLarge(table) && isOld(table))
    .map((table) => ({ kind: 'reads all of', what: table }));
}

const MADE = /^create (?:virtual )?table (?:if not exists )?(\w+)/;
const RENAMED = /^alter table \w+ rename to (\w+)/;
const madeBy = (statement: string) => MADE.exec(statement)?.[1] ?? RENAMED.exec(statement)?.[1];

/**
 * A copy of the database elsewhere runs the same step, and has to come out the same. So a step works with
 * nothing but the rows.
 */
const UNSTEADY =
  /\b(?:random|randomblob|last_insert_rowid|changes|total_changes)\s*\(|'now'|\bcurrent_(?:time|date|timestamp)\b|\b(?:unixepoch|date|time|datetime|julianday)\s*\(\s*\)|\bstrftime\s*\(\s*'[^']*'\s*\)/i;

function risksOf(original: string, known: Known): Said[] {
  const statement = plain(original);
  const unsteady = UNSTEADY.exec(original)?.[0];
  const fits = KINDS.map(([pattern, risk]) => ({ found: pattern.exec(statement), risk })).find(
    ({ found }) => found !== null,
  );
  const risk = fits?.risk(fits.found?.slice(1) ?? [], known);
  const unknown = {
    kind: 'does something unknown:',
    what: original.split(/\s+/).slice(0, 3).join(' '),
  };
  const first = fits === undefined ? unknown : risk;
  const read_too = read(statement, known).filter(({ what }) => what !== first?.what);
  return [
    ...(first ? [first] : []),
    ...read_too,
    ...(unsteady === undefined
      ? []
      : [{ kind: 'comes out differently each time:', what: unsteady }]),
  ];
}

/** What a database has that older code may name: tables, views, columns, and what may not be there twice. */
function things(database: DatabaseSync): Set<string> {
  const rows = database
    .prepare(
      `SELECT name AS thing FROM sqlite_master WHERE type IN ('table', 'view')
       UNION SELECT m.name || '.' || c.name FROM sqlite_master m, pragma_table_xinfo(m.name) c
         WHERE m.type IN ('table', 'view')
       UNION SELECT m.name || ' (' || (
           SELECT group_concat(coalesce(name, '-')) FROM pragma_index_info(i.name)) || ')'
           || coalesce((SELECT substr(sql, instr(upper(sql), ' WHERE ')) FROM sqlite_master
             WHERE name = i.name AND i.partial = 1), '')
         FROM sqlite_master m, pragma_index_list(m.name) i WHERE m.type = 'table' AND i."unique" = 1`,
    )
    .all();
  return new Set(rows.map(({ thing }) => String(thing)));
}

function failed(database: DatabaseSync, sql: string): Said[] {
  try {
    database.exec(sql);
    return [];
  } catch (error) {
    return [{ kind: 'fails:', what: String(error) }];
  }
}

interface Looked {
  readonly risks: readonly Risk[];
  /** Whether something that older code may name is gone after it. */
  readonly takesAway: boolean;
}

/** Runs the steps in an empty database, and looks at each: at its words, and at what is missing after it. */
function look(steps: readonly Step[]): Looked[] {
  const database = new DatabaseSync(':memory:');
  let before = things(database);
  const looked = steps.map(({ path, sql }) => {
    // A table that this step made, or put aside to copy it, is its own.
    const own = new Set<string>();
    const isOld = (table: string) => before.has(table) && !own.has(table);
    const risks = apart(sql).flatMap((statement) => {
      const said = risksOf(statement, { isOld });
      const made = madeBy(plain(statement));
      if (made !== undefined && !isOld(made)) {
        own.add(made);
      }
      // Once it was dropped or renamed, the name is free for a new one.
      const freed = said.find(({ kind }) => kind === 'drops' || kind === 'renames')?.what;
      if (freed !== undefined) {
        own.add(freed);
      }
      return said;
    });
    const fault = failed(database, sql);
    const after = things(database);
    const gone = [...before].filter((thing) => !after.has(thing));
    // With a table, all that is in it is gone. That needs no line of its own.
    const unsaid = gone.filter(
      (thing) =>
        !risks.some(({ what }) => what === thing) &&
        !gone.some((table) => thing.startsWith(`${table}.`) || thing.startsWith(`${table} (`)),
    );
    before = after;
    const all = [...risks, ...unsaid.map((what) => ({ kind: 'drops', what })), ...fault];
    return { risks: all.map((risk) => ({ place: path, ...risk })), takesAway: gone.length > 0 };
  });
  database.close();
  return looked;
}

/** All that is risky in the steps of one database, in their order. */
export const risksIn = (steps: readonly Step[]): Risk[] =>
  look(steps).flatMap(({ risks }) => risks);

const ROW = /^\| `([^`]+)` \| ([^|`]+) `([^`]+)` \| *(\S[^|]*)\|$/gm;
const shown = ({ place, kind, what }: Risk) => `${place} ${kind} ${what}`;
const LIST = 'docs/risky-steps.md';

/** Compares the risks with the rows of the list, in both directions. */
export function unlistedRisks(risks: readonly Risk[], list: string): string[] {
  const rows = [...list.matchAll(ROW)];
  const listed = rows.map(([, place = '', kind = '', what = '']) => shown({ place, kind, what }));
  const found = [...new Set(risks.map(shown))];
  return [
    ...found
      .filter((risk) => !listed.includes(risk))
      .map((risk) => `${risk}. See ${LIST}: take the safe way, or say there why not`),
    ...listed
      .filter((risk) => !found.includes(risk))
      .map((risk) => `in ${LIST}, but no longer true: ${risk}`),
  ];
}

/** Whether the count of steps that a release must know covers the last step that took something away. */
export function readableTooEarly(steps: readonly Step[], readableFrom: number): string[] {
  const last = look(steps).findLastIndex(({ takesAway }) => takesAway) + 1;
  return last > readableFrom
    ? [
        `${steps[last - 1]?.path ?? ''} takes something away: READABLE_FROM has to be ${last} or more`,
      ]
    : [];
}

const lineOf = ({ name, sql }: Step) =>
  `${createHash('sha256').update(sql).digest('hex')} ${name}\n`;

/** The list of the steps that went out with a release, one line for each. */
export const releasedList = (steps: readonly Step[]): string => steps.map(lineOf).join('');

/** A list only grows. Lines can get lost when two branches are joined. */
export const shorterThan = (released: string, before: string): string[] =>
  released.startsWith(before) ? [] : ['a step is missing in the list of those that went out'];

/** What is missing in the list before a release can go out. */
export function notWrittenDown(steps: readonly Step[], released: string): string[] {
  return changedSteps(steps, released).length === 0 && releasedList(steps) !== released
    ? ['its newest steps are not in the list of those that went out']
    : changedSteps(steps, released);
}

/** A database that has seen a step refuses a release in which it is another one, or in another place. */
export function changedSteps(steps: readonly Step[], released: string): string[] {
  const lines = released.split('\n').filter((line) => line !== '');
  return lines.flatMap((line, at) => {
    const step = steps[at];
    const name = line.split(' ')[1] ?? line;
    return step !== undefined && lineOf(step) === `${line}\n`
      ? []
      : [`step ${at + 1}, ${name}, went out with a release: leave it as it was, and add a new one`];
  });
}
