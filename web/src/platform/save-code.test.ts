import { expect, it } from 'vitest';
import { dotWidth } from './save-code.ts';

it.each([
  ['a small code', 29, 68],
  ['a code of a long address', 65, 30],
  ['more dots than pixels', 3_000, 1],
])('draws %s with whole pixels', (_, dots, width) => {
  expect(dotWidth(dots)).toBe(width);
});
