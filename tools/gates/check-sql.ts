import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { DATABASES, stepsIn } from '../upgrades/steps.ts';
import { report } from './files.ts';
import { notInList, Plans } from './long-reads.ts';
import { listOf, notAsListed, Postgres, type Statement, stepFiles } from './sql.ts';

// Sends every step and every statement of `crates/store` to a PostgreSQL that runs inside this
// process. The managed service has a database of its own, in `crates/cloud`, which stays SQLite.

// How many lines the list has. Lower it with each that goes. Never raise it: write the SQL so that
// both understand it, or give a second text with `two_texts!`.
const MOST = 400;
const LIST = 'tools/gates/only-sqlite.txt';
// Statements that read all of a large table. Lower it with each that goes, and never raise it.
const MOST_LONG = 77;
const LONG = 'tools/gates/long-reads.txt';
const STEPS = 'crates/store/migrations';
const MEGABYTES_50 = 50_000_000;

const steps = stepFiles(readdirSync(STEPS)).map((name) => ({
  name,
  sql: readFileSync(`${STEPS}/${name}`, 'utf8'),
}));
const found = statementsOf('openmind-store');
// The copy for reports is always SQLite, and its own table has one row. What reports ask of it is asked
// of the live database too, and is looked at there.
const isOfCopy = ({ place }: Statement) => place.startsWith('apart::copy::');
const statements = found.filter((one) => !one.is_step && !isOfCopy(one));
const inFiles = new Set(steps.map(({ sql }) => sql));
const withoutFile = found.filter((one) => one.is_step && !inFiles.has(one.sqlite));
// The store makes two tables itself, before the first step.
const makesTables = ({ sqlite }: Statement) => /^\s*CREATE TABLE\b/.test(sqlite);
const own = statements
  .filter(makesTables)
  .map(({ place, sqlite }) => ({ name: place, sql: sqlite }));
const postgres = await Postgres.start();
const refusals = [
  ...(await postgres.refusedSteps([...own, ...steps])),
  ...(await postgres.refusedStatements(statements.filter((one) => !makesTables(one)))),
];
await postgres.stop();
const plans = new Plans([...own, ...stepsIn(DATABASES[0].list)]);
const long = plans.longReads(statements);
plans.close();

// For taking lines out. It adds new ones too, which MOST then refuses.
if (process.argv.includes('--write')) {
  writeFileSync(LIST, listOf(refusals));
  writeFileSync(LONG, `${long.join('\n')}\n`);
}
report('check-sql', [
  ...notAsListed(refusals, readFileSync(LIST, 'utf8'), MOST),
  ...notInList(long, readFileSync(LONG, 'utf8'), MOST_LONG),
  ...withoutFile.map(({ place }) => `${place}: a step has to be a file in ${STEPS}`),
]);

/** The compiler writes out the macros first, because many a statement is put together by one. */
function statementsOf(name: string): readonly Statement[] {
  const options = { encoding: 'utf8', maxBuffer: MEGABYTES_50 } as const;
  const written = execFileSync(
    'cargo',
    ['rustc', '--locked', '-q', '-p', name, '--lib', '--', '-Zunpretty=expanded'],
    {
      ...options,
      env: { ...process.env, RUSTC_WRAPPER: resolve('tools/statements/rustc-with-expansion.sh') },
    },
  );
  const found: unknown = JSON.parse(
    execFileSync('cargo', ['run', '--locked', '-q', '-p', 'openmind-statements'], {
      ...options,
      input: written,
    }),
  );
  if (!areStatements(found)) {
    throw new Error('openmind-statements has another form');
  }
  return found;
}

function areStatements(found: unknown): found is readonly Statement[] {
  return (
    Array.isArray(found) &&
    found.every(
      (one: unknown) =>
        typeof one === 'object' &&
        one !== null &&
        'place' in one &&
        'sqlite' in one &&
        'postgres' in one &&
        'is_step' in one,
    )
  );
}
