import { expect, it } from 'vitest';
import { smallSize } from './shrink.ts';

it.each([
  ['a photo of a phone', [4000, 3000], [853, 640]],
  ['one on its side', [3000, 4000], [640, 853]],
  ['a very wide one', [8000, 1000], [1600, 200]],
  ['a small one', [300, 200], [300, 200]],
  ['a line', [12_000, 1], [1600, 1]],
] as const)('makes %s small in its own shape', (_, [width, height], [small, low]) => {
  expect(smallSize(width, height)).toEqual({ width: small, height: low });
});
