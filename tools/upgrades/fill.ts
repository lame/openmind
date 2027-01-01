import type { DatabaseSync } from 'node:sqlite';

/** How many rows a table gets. */
export type Sizes = (table: string) => number;

/** SQL for the value of a column, where `@` stands for the number of the row. */
type Value = string;

interface Column {
  readonly name: string;
  readonly values: readonly Value[];
}

interface Points {
  readonly to: string;
  readonly column: string;
  /** Columns that point to one row together have the same number. */
  readonly number: number;
}

/** So many ways to fill a row are tried before a person has to help. */
const TRIES = 5_000;
/** So many rows are tried at once. */
const SOME = 20;

/** A table for which more are wanted has to get most of them. Of others, some rows are the same. */
const FEW = 1_000;

const text = (row: Record<string, unknown>, name: string) => String(row[name]);

/** The values that a column may have, where its table names them. */
function named(sql: string, column: string): Value[] {
  const lists = sql.matchAll(new RegExp(`\\b${column} (?:IN \\(|= |<> |BETWEEN )([^()]*)`, 'g'));
  return [...lists].flatMap(([, list = '']) => list.match(/'[^']*'|-?\b\d+\b/g) ?? []);
}

function usual(column: string, type: string): Value[] {
  if (type === 'INTEGER') {
    return ['(@ + 1)', '0', '1', '-1'];
  }
  const own = `printf('${column.slice(0, 3)}_%026d', @)`;
  return column.endsWith('_json') ? ["'{}'", "'[]'"] : [own, "'2027-01-04'", "'2027-01'", "'USD'"];
}

/** Fills the tables of any step with made-up rows that keep their rules and point to each other. */
export class Filler {
  private readonly database: DatabaseSync;
  private readonly sizes: Sizes;
  private readonly chosen = new Map<string, ReadonlyMap<string, Value>>();

  constructor(database: DatabaseSync, sizes: Sizes) {
    this.database = database;
    this.sizes = sizes;
  }

  tables(): Map<string, string> {
    const rows = this.database
      .prepare(
        "SELECT name, sql FROM sqlite_schema WHERE type = 'table' AND name NOT GLOB 'sqlite_*'",
      )
      .all();
    return new Map(rows.map((row) => [text(row, 'name'), text(row, 'sql')]));
  }

  count(table: string): number {
    return Number(this.database.prepare(`SELECT count(*) AS n FROM ${table}`).get()?.['n']);
  }

  /** Fills tables that are empty. Answers how many rows each has then. */
  fill(tables: readonly string[]): Map<string, number> {
    const triggers = this.database
      .prepare("SELECT name, sql FROM sqlite_schema WHERE type = 'trigger'")
      .all();
    // The triggers say how rows may change over time. These rows were always like this.
    this.database.exec('PRAGMA foreign_keys = OFF; BEGIN');
    this.database.exec(triggers.map((row) => `DROP TRIGGER ${text(row, 'name')};`).join(''));
    const counts = new Map(tables.map((table) => [table, this.fillOne(table)]));
    this.database.exec(triggers.map((row) => `${text(row, 'sql')};`).join('\n'));
    this.database.exec('COMMIT; PRAGMA foreign_keys = ON');
    return counts;
  }

  private fillOne(table: string): number {
    const sql = this.tables().get(table) ?? '';
    const wanted = this.rows(table, sql);
    if (wanted === 0) {
      return 0;
    }
    const values = this.choose(table, sql, wanted);
    this.chosen.set(table, values);
    this.database.exec(insert(table, values, wanted));
    const count = this.count(table);
    if (wanted > FEW && count < wanted / 2) {
      throw new Error(`${table} got only ${String(count)} rows of ${String(wanted)}`);
    }
    return count;
  }

  /** Tables that hold only one row say so. */
  private rows(table: string, sql: string): number {
    return /\bonly_one\b/.test(sql) ? 1 : this.sizes(table);
  }

  private columns(table: string, sql: string): Column[] {
    const points = this.points(table);
    const rows = this.database.prepare(`PRAGMA table_info(${table})`).all();
    return rows.map((row) => {
      const name = text(row, 'name');
      const to = points.get(name);
      const names = named(sql, name);
      const own = to === undefined ? usual(name, text(row, 'type')) : [this.pointing(to)];
      const may = names.length === 0 ? own : [...names, ...own];
      const isEmpty = row['notnull'] === 0 && row['pk'] === 0;
      return { name, values: isEmpty ? [...may, 'NULL'] : may };
    });
  }

  /** A way to fill rows that the table takes: many of them, or at least one. */
  private choose(table: string, sql: string, wanted: number): ReadonlyMap<string, Value> {
    const columns = this.columns(table, sql);
    const some = Math.min(wanted, SOME);
    const values =
      this.look(table, columns, { rows: some, tries: wanted > FEW ? TRIES : SOME * SOME }) ??
      this.look(table, columns, { rows: 1, tries: TRIES });
    if (values === null) {
      throw new Error(`no row was found that fits into ${table}`);
    }
    return values;
  }

  private look(
    table: string,
    columns: readonly Column[],
    { rows, tries }: { readonly rows: number; readonly tries: number },
  ): ReadonlyMap<string, Value> | null {
    // Always the same numbers, so that a step fails each time or never.
    let random = 1;
    const among = (count: number) => {
      random = (random * 48_271) % 2_147_483_647;
      return random % count;
    };
    for (let tried = 0; tried < tries; tried += 1) {
      const pick = ({ name, values }: Column): [string, Value] => {
        // Mostly the usual one, because most rules are about a few columns.
        const at = tried === 0 || among(3) > 0 ? 0 : among(values.length);
        return [name, values[at] ?? 'NULL'];
      };
      const values = new Map(columns.map(pick));
      if (this.fits(insert(table, values, rows), rows)) {
        return values;
      }
    }
    return null;
  }

  /** Whether most of the rows go in. */
  private fits(sql: string, rows: number): boolean {
    this.database.exec('SAVEPOINT tried');
    const { changes } = this.database.prepare(sql).run();
    this.database.exec('ROLLBACK TO tried; RELEASE tried');
    return Number(changes) > rows / 2;
  }

  private points(table: string): Map<string, Points> {
    const rows = this.database.prepare(`PRAGMA foreign_key_list(${table})`).all();
    const last = Math.max(...rows.map((row) => Number(row['id'])));
    return new Map(
      // The last one in the table comes first here.
      rows.reverse().map((row) => {
        const to = text(row, 'table');
        // Without a name it is the key of the other table, in its order.
        const column = row['to'] === null ? this.key(to, Number(row['seq'])) : text(row, 'to');
        return [text(row, 'from'), { to, column, number: last - Number(row['id']) }];
      }),
    );
  }

  private key(table: string, place: number): string {
    const row = this.database
      .prepare(`SELECT name FROM pragma_table_info('${table}') WHERE pk = ${String(place + 1)}`)
      .get();
    return row === undefined ? '' : text(row, 'name');
  }

  /** What is in the other table. Each column that points walks at its own pace, so pairs differ. */
  private pointing({ to, column, number }: Points): Value {
    const rows = this.rows(to, this.tables().get(to) ?? '');
    if (rows === 0) {
      return 'NULL';
    }
    const many = String(rows);
    const pace = String(number);
    const row = number === 0 ? '@' : `(@ + ${pace} + @ / ${many} * ${pace})`;
    const value = this.chosen.get(to)?.get(column) ?? usual(column, 'TEXT')[0] ?? '';
    return value.replaceAll('@', `(${row} % ${many})`);
  }
}

function insert(table: string, values: ReadonlyMap<string, Value>, rows: number): string {
  const all = [...values.values()].map((value) => value.replaceAll('@', 'n'));
  return `WITH RECURSIVE numbers (n) AS (
      SELECT 0 UNION ALL SELECT n + 1 FROM numbers WHERE n + 1 < ${String(rows)})
    INSERT OR IGNORE INTO ${table} (${[...values.keys()].join(', ')}) SELECT ${all.join(', ')} FROM numbers`;
}
