import type { DatabaseSync } from 'node:sqlite';
import { Filler, type Sizes } from './fill.ts';
import type { Step } from './steps.ts';

/** What one step did to a full database. */
export interface Walked {
  readonly step: Step;
  readonly ms: number;
  /** Tables that hold fewer rows than before, or are gone. */
  readonly emptied: readonly string[];
}

/**
 * The first drafts of these tables were never written to, and the steps that made them anew say so. They
 * would fail if there were rows. That was before the first release.
 */
const UNUSED: Readonly<Record<string, string>> = {
  standing_appointments: 'standing_times',
  course_runs: 'courses',
  course_enrolments: 'courses',
};

/**
 * Runs the steps one after the other, and fills every new table before the next one. So each step meets
 * a full database, as it would in a company that comes from the release before it.
 */
export function walk(
  database: DatabaseSync,
  steps: readonly Step[],
  {
    sizes,
    clock,
    from = 0,
    hear = () => undefined,
  }: {
    readonly sizes: Sizes;
    readonly clock: () => number;
    /** So many steps ran long ago, when nothing was in the database yet. */
    readonly from?: number;
    readonly hear?: (walked: Walked) => void;
  },
): Walked[] {
  const done = new Set<string>();
  const unused = (table: string) => {
    const until = UNUSED[table];
    return until !== undefined && steps.some(({ name }) => name === until) && !done.has(until);
  };
  const filler = new Filler(database, (table) => (unused(table) ? 0 : sizes(table)));
  database.exec('PRAGMA foreign_keys = ON');
  for (const step of steps.slice(0, from)) {
    run(database, step, clock);
    done.add(step.name);
  }
  let before = filler.fill([...filler.tables().keys()]);
  return steps.slice(from).map((step) => {
    const ms = run(database, step, clock);
    done.add(step.name);
    const names = [...filler.tables().keys()];
    const now = new Map(names.map((name) => [name, filler.count(name)]));
    const emptied = [...before].filter(([name, rows]) => (now.get(name) ?? 0) < rows);
    const filled = filler.fill(names.filter((name) => now.get(name) === 0));
    before = new Map([...now, ...filled]);
    const walked = { step, ms, emptied: emptied.map(([name]) => name) };
    hear(walked);
    return walked;
  });
}

function run(database: DatabaseSync, step: Step, clock: () => number): number {
  const began = clock();
  try {
    database.exec('BEGIN');
    database.exec(step.sql);
    database.exec('COMMIT');
  } catch (error) {
    throw new Error(`${step.path} fails in a database with rows: ${String(error)}`, {
      cause: error,
    });
  }
  return clock() - began;
}
