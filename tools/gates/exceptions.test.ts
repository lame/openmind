import { describe, expect, it } from 'vitest';
import { unlistedExceptions } from './exceptions.ts';

const file = (path: string, text: string) => ({ path, bytes: text.length, text });

describe('check-exceptions', () => {
  it('names each exception that is not in the list', () => {
    const rust = '#[expect(clippy::panic, clippy::todo, reason = "a (real) reason")]\nfn a() {}';
    const script = '// eslint-disable-next-line no-console -- a reason\n// @ts-expect-error: why\n';
    expect(unlistedExceptions([file('a.rs', rust), file('b.ts', script)], '')).toEqual([
      'not in docs/lint-exceptions.md: a.rs | clippy::panic',
      'not in docs/lint-exceptions.md: a.rs | clippy::todo',
      'not in docs/lint-exceptions.md: b.ts | no-console',
      'not in docs/lint-exceptions.md: b.ts | every rule',
    ]);
  });

  it('sees an attribute over several lines, and one for a whole file', () => {
    const rust = '#![allow(\n    clippy::panic,\n    reason = "x"\n)]';
    expect(unlistedExceptions([file('a.rs', rust)], '')).toHaveLength(1);
  });

  it('is content when the list matches, and counts repeats', () => {
    const row = '| `a.rs` | `clippy::panic` | why |\n';
    const once = '#[expect(clippy::panic, reason = "x")]\n';
    expect(unlistedExceptions([file('a.rs', once)], row)).toEqual([]);
    expect(unlistedExceptions([file('a.rs', once + once)], row)).toHaveLength(1);
  });

  it('asks to remove a row that is no longer true', () => {
    expect(unlistedExceptions([], '| `a.rs` | `clippy::panic` | why |')).toEqual([
      'listed, but no longer in the code: a.rs | clippy::panic',
    ]);
  });
});
