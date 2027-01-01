import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { Copy } from './repository.ts';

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

type Refused = readonly [string, Record<string, string>, RegExp];

const refused: readonly Refused[] = [
  [
    'an `any`',
    { 'tools/bad.ts': 'export const read = (value: any): string => String(value);\n' },
    /no-explicit-any/,
  ],
  ['a type error', { 'tools/bad.ts': "export const count: number = 'one';\n" }, /TS2322/],
  [
    'a type assertion',
    { 'tools/bad.ts': 'export const read = (value: unknown) => value as string;\n' },
    /consistent-type-assertions/,
  ],
  ['a TypeScript function with 11 branches', { 'tools/bad.ts': branchyScript }, /complexity of 11/],
  ['a Rust function with 11 branches', inCore('bad', branchyRust), /`pick` has a complexity of 11/],
  [
    'rules that reach for Cloudflare',
    {
      'crates/core/Cargo.toml': readFileSync('crates/core/Cargo.toml', 'utf8').replace(
        '[dependencies]',
        '[dependencies]\nworker = "0.10"',
      ),
    },
    /core may not use worker/,
  ],
  [
    'an unwrap',
    inCore(
      'bad',
      '//! Test.\n\npub fn first(list: &[u8]) -> u8 {\n    *list.first().unwrap()\n}\n',
    ),
    /used `unwrap\(\)`/,
  ],
  [
    'a generated file that is out of date',
    { 'generated/permissions.md': 'Everyone may do everything.\n' },
    /generated\/permissions\.md is out of date/,
  ],
  ['code that is not formatted', { 'tools/bad.ts': 'export const a   = 1\n' }, /format/],
  [
    'an exception that is not listed',
    { 'tools/bad.ts': '// eslint-disable-next-line no-var -- a test\nexport var a = 1;\n' },
    /not in docs\/lint-exceptions\.md: tools\/bad\.ts \| no-var/,
  ],
  [
    "a person's address",
    { 'docs/bad.md': `Write to ${['someone', 'gmail.com'].join('@')}.\n` },
    /docs\/bad\.md:1: an email address/,
  ],
  ['a key', { 'docs/bad.md': `aws_secret_access_key = "${madeUpKey}"\n` }, /AWSSecretAccessKey/],
];

/**
 * The last word names the gates that are left out: those that this bad commit has nothing to do
 * with, and that take minutes.
 */
const refusedWithout: readonly (readonly [...Refused, string])[] = [
  [
    'a failing Rust test',
    inCore(
      'bad',
      '//! Test.\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn sums() {\n        assert_eq!(1 + 1, 3);\n    }\n}\n',
    ),
    /tests::sums/,
    'tests web',
  ],
  [
    'a failing TypeScript test',
    {
      'tools/bad.test.ts':
        "import { expect, it } from 'vitest';\n\nit('sums', () => {\n  expect(1 + 1).toBe(3);\n});\n",
    },
    /expected 2 to be 3/,
    'tests rust,tests in the Workers runtime',
  ],
  [
    'SQL that only SQLite understands',
    {
      'crates/store/src/columns.rs': `${readFileSync('crates/store/src/columns.rs', 'utf8')}
pub const BAD: &str = "INSERT OR IGNORE INTO people (person_id) VALUES (?)";
`,
    },
    /columns::BAD: PostgreSQL refuses this: syntax error at or near "OR"/,
    'tests,clippy,clippy for wasm,generated files',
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

  it('let a good commit through', () => {
    const good = copy.commit({
      'docs/good.md': 'A note.\n',
      'tools/good.ts': 'export const one = 1;\n',
    });
    expect(good.made, good.output).toBe(true);
  });

  // The tests pass here, so they could only make this slower.
  it.each(refused)('refuse %s', (_, files, reason) => {
    const attempt = copy.commit(files, 'tests');
    expect(attempt.output).toMatch(reason);
    expect(attempt.made).toBe(false);
  });

  it.each(refusedWithout)('refuse %s', (_, files, reason, without) => {
    const attempt = copy.commit(files, without);
    expect(attempt.output).toMatch(reason);
    expect(attempt.made).toBe(false);
  });
});
