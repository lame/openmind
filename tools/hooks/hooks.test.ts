import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { Copy, gates } from './repository.ts';

const branches = (line: (n: number) => string) =>
  Array.from({ length: 10 }, (_, n) => line(n)).join('\n');

const branchyScript = `export function pick(n: number): number {
${branches((n) => `  if (n === ${n}) {\n    return ${n + 1};\n  }`)}
  return 0;
}
`;

const branchyRust = `//! Test.

pub fn pick(n: u32) -> u32 {
${branches((n) => `    if n == ${n} {\n        return ${n + 1};\n    }`)}
    0
}
`;

// Added to the real crate, so the crates that use it still build.
const inCore = (name: string, text: string) => ({
  'crates/core/src/lib.rs': `${readFileSync('crates/core/src/lib.rs', 'utf8')}\npub mod ${name};\n`,
  [`crates/core/src/${name}.rs`]: text,
});

const madeUpKey = createHash('sha256').update('made up').digest('base64').slice(0, 40);

const rustTest = (name: string, sum: number) => ({
  [`crates/core/tests/${name}.rs`]: `//! Test.\n\n#[test]\nfn sums() {\n    assert_eq!(1 + 1, ${sum});\n}\n`,
});
const scriptTest = (name: string, sum: number) => ({
  [`tools/${name}.test.ts`]: `import { expect, it } from 'vitest';\n\nit('sums', () => {\n  expect(1 + 1).toBe(${sum});\n});\n`,
});

/**
 * Leaves the gates that run tests as they are, but gives them next to nothing to run: one crate, and
 * the test files that a commit here adds. All the tests run in checks of their own, with the same
 * commands. Here they would take an hour and prove nothing more about the hooks.
 */
const fewTests = {
  'Cargo.toml': readFileSync('Cargo.toml', 'utf8').replace(
    '[workspace]\n',
    '[workspace]\ndefault-members = ["crates/core"]\n',
  ),
  'vitest.config.ts': `import { defineConfig } from 'vitest/config';

const include = ['tools/*-sum.test.ts'];

export default defineConfig({
  test: {
    projects: [
      { test: { name: 'unit', include } },
      { test: { name: 'web', include } },
      { test: { name: 'worker', include } },
    ],
  },
});
`,
};

/** What is refused, the commit, the gate that has to refuse it, and what it has to say. */
type Refused = readonly [string, Record<string, string>, string, readonly RegExp[]];

const refused: readonly Refused[] = [
  [
    // One commit, because each run of this gate reads the whole repository.
    'an `any`, a type assertion and a TypeScript function with 11 branches',
    {
      'tools/bad-any.ts': 'export const read = (value: any): string => String(value);\n',
      'tools/bad-assertion.ts': 'export const read = (value: unknown) => value as string;\n',
      'tools/bad-branches.ts': branchyScript,
    },
    'lint web',
    [/no-explicit-any/, /consistent-type-assertions/, /complexity of 11/],
  ],
  [
    'a type error',
    { 'tools/bad.ts': "export const count: number = 'one';\n" },
    'types',
    [/TS2322/],
  ],
  [
    'a Rust function with 11 branches',
    inCore('bad', branchyRust),
    'complexity',
    [/`pick` has a complexity of 11/],
  ],
  [
    'rules that reach for Cloudflare',
    {
      'crates/core/Cargo.toml': readFileSync('crates/core/Cargo.toml', 'utf8').replace(
        '[dependencies]',
        '[dependencies]\nworker = "0.10"',
      ),
    },
    'borders',
    [/core may not use worker/],
  ],
  [
    'a step that takes a table away, and a Worker that would give up its data',
    {
      'crates/store/src/migrations.rs': readFileSync(
        'crates/store/src/migrations.rs',
        'utf8',
      ).replace(
        'pub const ALL: &[Migration] = &[\n',
        'pub const ALL: &[Migration] = &[\n    Migration {\n        name: "bad",\n        sql: include_str!("../migrations/9999_bad.sql"),\n    },\n',
      ),
      'crates/store/migrations/9999_bad.sql': 'DELETE FROM people;\nVACUUM;\n',
      'crates/control/wrangler.jsonc': readFileSync(
        'crates/control/wrangler.jsonc',
        'utf8',
      ).replace('"new_sqlite_classes"', '"deleted_classes"'),
    },
    'safe upgrades',
    [/9999_bad\.sql does something unknown: VACUUM/, /deletes all data of ControlRoom/],
  ],
  [
    'an unwrap',
    inCore(
      'bad',
      '//! Test.\n\npub fn first(list: &[u8]) -> u8 {\n    *list.first().unwrap()\n}\n',
    ),
    'clippy',
    [/used `unwrap\(\)`/],
  ],
  [
    'a generated file that is out of date',
    { 'generated/permissions.md': 'Everyone may do everything.\n' },
    'generated files',
    [/generated\/permissions\.md is out of date/],
  ],
  [
    'code that is not formatted',
    { 'tools/bad.ts': 'export const a   = 1\n' },
    'format web',
    [/tools\/bad\.ts format/],
  ],
  [
    'Rust that is not formatted',
    inCore('bad', '//! Test.\n\npub const  ONE: u8 = 1;\n'),
    'format rust',
    [/Diff in .*bad\.rs/],
  ],
  [
    'an old kind of cryptography',
    { 'tools/bad.ts': `export const kind = '${['sha', '1'].join('')}';\n` },
    'cryptography',
    [/tools\/bad\.ts:1: /],
  ],
  [
    'a shared part of the screens that uses one screen',
    { 'web/src/ui/bad.ts': "export * from '../domain/money.ts';\n" },
    'borders web',
    [/ui-uses-only-what-it-may/],
  ],
  [
    'an amount with parts',
    inCore('bad', '//! Test.\n\npub const PRICE: f64 = 12.5;\n'),
    'exact money',
    [/crates\/core\/src\/bad\.rs:3: a number with parts/],
  ],
  [
    'a form that says nothing while someone types',
    { 'web/src/parts/bad.tsx': 'export const Bad = () => <form />;\n' },
    'typed fields',
    [/see docs\/untyped-fields\.md: web\/src\/parts\/bad\.tsx/],
  ],
  [
    'an exception that is not listed',
    { 'tools/bad.ts': '// eslint-disable-next-line no-var -- a test\nexport var a = 1;\n' },
    'lint exceptions',
    [/not in docs\/lint-exceptions\.md: tools\/bad\.ts \| no-var/],
  ],
  [
    "a person's address",
    { 'docs/bad.md': `Write to ${['someone', 'gmail.com'].join('@')}.\n` },
    'private data',
    [/docs\/bad\.md:1: an email address/],
  ],
  [
    'a key',
    { 'docs/bad.md': `aws_secret_access_key = "${madeUpKey}"\n` },
    'secrets',
    [/AWSSecretAccessKey/],
  ],
  [
    'a failing Rust test',
    { ...fewTests, ...rustTest('bad', 3) },
    'tests rust',
    [/---- sums stdout ----/],
  ],
  [
    'a failing TypeScript test',
    { ...fewTests, ...scriptTest('bad-sum', 3) },
    'tests web',
    [/expected 2 to be 3/],
  ],
  [
    'a failing test in the Workers runtime',
    { ...fewTests, ...scriptTest('bad-sum', 3), 'web/bad.css': '' },
    'tests in the Workers runtime',
    [/expected 2 to be 3/],
  ],
  [
    'SQL that only SQLite understands, and some that reads a large table',
    {
      'crates/store/src/columns.rs': `${readFileSync('crates/store/src/columns.rs', 'utf8')}
pub const BAD: &str = "INSERT OR IGNORE INTO people (person_id) VALUES (?)";
pub const SLOW: &str = "SELECT booking_id FROM bookings WHERE source = ?";
`,
    },
    'sql for both databases',
    [
      /columns::BAD: PostgreSQL refuses this: syntax error at or near "OR"/,
      /columns::SLOW \| bookings \| scan: reads a large table/,
    ],
  ],
];

describe('the commit hooks', () => {
  let copy: Copy;
  beforeAll(() => {
    copy = new Copy();
  });
  afterAll(() => {
    copy.remove();
  });

  it('let a good commit through, with every gate', () => {
    const good = copy.commit({
      ...fewTests,
      'tools/complexity/Cargo.toml': `${readFileSync('tools/complexity/Cargo.toml', 'utf8')}# A note.\n`,
      ...rustTest('good', 2),
      ...scriptTest('good-sum', 2),
      'docs/good.md': 'A note.\n',
      'tools/good.ts': 'export const one = 1;\n',
    });
    expect(good.made, good.output).toBe(true);
    // None is skipped because no file here is of its kind.
    expect(good.output).toContain(`${gates().length} passed`);
    expect(good.output).not.toContain('skipped');
  });

  // The other gates would let these commits through, or say the same later, so they are left out.
  it.each(refused)('refuse %s', (_, files, gate, reasons) => {
    const attempt = copy.commit(files, gate);
    for (const reason of reasons) {
      expect(attempt.output).toMatch(reason);
    }
    expect(attempt.made).toBe(false);
  });
});
