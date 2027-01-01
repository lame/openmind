import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { WITHOUT_CENTS } from '../../web/src/domain/money.ts';

it('names the same currencies without cents in Rust and on the web', () => {
  const rust = readFileSync('crates/core/src/money.rs', 'utf8');
  const [, list = ''] = /NOT_IN_HUNDREDTHS: [^=]*= \[([^\]]*)\]/.exec(rust) ?? [];
  const codes = [...list.matchAll(/"([A-Z]{3})"/g)].map(([, code]) => code);
  expect(codes).toEqual([...WITHOUT_CENTS]);
});
