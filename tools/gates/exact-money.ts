import type { SourceFile } from './files.ts';

/** Where a number is no amount, and has parts: chances, averages, and seconds of a video. In
 * flag_tests.rs a website reports a number that can be cents or milliseconds. */
const PARTS_ALLOWED = new Set([
  'crates/adapters/src/stream.rs',
  'crates/contract/src/flag_tests.rs',
  'crates/core/src/experiment/judge.rs',
  'crates/core/src/flag/clause.rs',
  'crates/core/src/measure/judge.rs',
  'crates/core/src/measure/judge/tests.rs',
  'crates/core/src/measure/numbers.rs',
  'crates/core/src/measure/verdict.rs',
]);

type Slip = readonly [pattern: RegExp, why: string];

const PARTS = 'REAL|FLOAT|DOUBLE|NUMERIC|DECIMAL';
const FRACTION = String.raw`(?:\d+(?:\.\d+(?:e[-+]?\d+)?|e[-+]?\d+)|\.\d+)`;

/** Rust that keeps a number with parts, or an amount as a bare number. */
const RUST: readonly Slip[] = [
  [/\bf(?:32|64)\b/g, 'a number with parts: only statistics have one'],
  [
    /\b(?:\w+_cents|pub (?:amount|price|tip|tax|fee)): *&?(?:\w+<)*(?:i32|i64|i128)\b/g,
    'an amount is `Cents`, not a bare number',
  ],
  // An `amount` without a sign counts units of use, such as emails.
  [
    /\b(?:\w+_cents|pub (?:price|tip|tax|fee)): *&?(?:\w+<)*(?:u32|u64|u128)\b/g,
    'an amount is `Cents`, not a bare number',
  ],
];

/** Of a table that is made or gets a column. */
const COLUMN: readonly Slip[] = [
  [new RegExp(String.raw`\w\s+(?:${PARTS})\b`, 'gi'), 'SQLite keeps this with parts'],
  [/\b\w+_cents\s+(?:TEXT|BLOB|ANY)\b/gi, 'an amount is kept as INTEGER'],
];

/** Of a query, in a migration or in Rust. */
const QUERY: readonly Slip[] = [
  [new RegExp(String.raw`\bAS\s+(?:${PARTS})\b`, 'gi'), 'this answers with parts'],
  [
    new RegExp(String.raw`[*/+-]\s*${FRACTION}(?![.\w])|(?<![.\w])${FRACTION}\s*[*/+-]`, 'gi'),
    'this calculates with parts',
  ],
];

/** The same length and the same lines, with nothing in it. */
const blank = (text: string): string => text.replaceAll(/[^\n]/g, ' ');

/** `avg(…)` and the like around an amount, up to the bracket that closes it. */
function averages(text: string): number[] {
  return [...text.matchAll(/\b(?:avg|round|total)\s*\(/gi)].flatMap(({ 0: said, index }) => {
    let [end, open] = [index + said.length, 1];
    while (end < text.length && open > 0) {
      open += { '(': 1, ')': -1 }[text.charAt(end)] ?? 0;
      end += 1;
    }
    return text.slice(index, end).includes('cents') ? [index] : [];
  });
}

const lineOf = (text: string, index: number): number => text.slice(0, index).split('\n').length;

function slips(path: string, text: string, all: readonly Slip[]): string[] {
  return all.flatMap(([pattern, why]) =>
    [...text.matchAll(pattern)].map(
      ({ index }) => `${path}:${String(lineOf(text, index))}: ${why}`,
    ),
  );
}

const queries = (path: string, text: string): string[] => [
  ...slips(path, text, QUERY),
  ...averages(text).map((at) => `${path}:${String(lineOf(text, at))}: this answers with parts`),
];

/** A comment, a text or a letter in Rust. A text may have what looks like a comment in it. */
const RUST_PARTS =
  /\/\/.*|\/\*[^]*?\*\/|r(#*)"[^]*?"\1|"(?:[^"\\]|\\[^])*"|'(?:[^'\\\n]|\\[^'\n]+)'/g;

function rust({ path, text }: SourceFile): string[] {
  const code = text.replaceAll(RUST_PARTS, blank);
  const isQuery = (said: string) => /\b(?:SELECT|UPDATE|INSERT|FROM|WHERE|\w+_cents)\b/.test(said);
  // Everything but the queries is taken away, so that the lines stay right.
  let from = 0;
  let asked = '';
  for (const { 0: said, index } of text.matchAll(RUST_PARTS)) {
    const isText = /^r?#*"/.test(said) && isQuery(said);
    asked += blank(text.slice(from, index)) + (isText ? said : blank(said));
    from = index + said.length;
  }
  return [...slips(path, code, RUST), ...queries(path, asked)];
}

const MADE = /\bCREATE\s+(?:TEMP\s+)?TABLE\s+(?:IF\s+NOT\s+EXISTS\s+)?"?(\w+)"?[^;]*;/gi;

/**
 * A strict table refuses 19.99 in a column of whole numbers. Another one would keep it. A copy that
 * the same migration drops again is no concern.
 */
const loose = (path: string, text: string): string[] =>
  [...text.matchAll(MADE)]
    .filter(({ 0: table, 1: name = '', index }) => {
      const isStrict = /\)[^)]*\bSTRICT\b[^)]*;$/i.test(table);
      const after = text.slice(index);
      return !isStrict && !new RegExp(String.raw`\bDROP TABLE "?${name}\b`, 'i').test(after);
    })
    .map(([, name = '']) => `${path}: the table ${name} is not STRICT`);

function migration({ path, text }: SourceFile): string[] {
  const bare = text.replaceAll(/--.*|\/\*[^]*?\*\/|'(?:[^']|'')*'/g, blank);
  const tables = bare.replaceAll(/[^;]*(?:;|$)/g, (said) =>
    /\b(?:CREATE|ALTER)\s+(?:TEMP\s+)?TABLE\b/i.test(said) ? said : blank(said),
  );
  return [...slips(path, tables, COLUMN), ...queries(path, bare), ...loose(path, bare)];
}

/**
 * Amounts are whole cents everywhere, so nothing is lost to rounding. The compilers and their lints
 * see most slips; this sees those that they can't: a type that is only named, and SQL.
 */
export function inexactMoney(files: readonly SourceFile[]): string[] {
  const ours = files.filter(({ path }) => path.startsWith('crates/'));
  return ours.flatMap((file) => {
    if (file.path.endsWith('.sql')) {
      return migration(file);
    }
    return file.path.endsWith('.rs') && !PARTS_ALLOWED.has(file.path) ? rust(file) : [];
  });
}
