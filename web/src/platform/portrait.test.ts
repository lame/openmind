import { expect, it } from 'vitest';
import { middleOf, wholeSize } from './portrait.ts';

it.each([
  ['a wide one', [1280, 720], { x: 280, y: 0, side: 720 }],
  ['a tall one', [3000, 4001], { x: 0, y: 500, side: 3000 }],
  ['a square', [480, 480], { x: 0, y: 0, side: 480 }],
] as const)('takes the middle of %s', (_, [width, height], square) => {
  expect(middleOf(width, height)).toEqual(square);
});

it.each([
  ['a wide one', [4000, 3000], 2000, [2000, 1500]],
  ['a tall one', [3000, 4000], 2000, [1500, 2000]],
  ['a small one', [300, 200], 2000, [300, 200]],
  ['a very thin one', [10_000, 1], 2000, [2000, 1]],
  ['a very thin tall one', [1, 10_000], 2000, [1, 2000]],
] as const)('takes the whole of %s', (_, [width, height], most, [wide, tall]) => {
  expect(wholeSize(width, height, most)).toEqual({ width: wide, height: tall });
});
