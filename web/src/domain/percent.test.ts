import { expect, it } from 'vitest';
import { equalParts, toBps } from './percent.ts';

it('reads percents, and gives 0 for what is none', () => {
  expect(['50', '33.33', '', 'half', '-5', '101'].map(toBps)).toEqual([5000, 3333, 0, 0, 0, 0]);
});

it('shares the whole', () => {
  expect(equalParts(2)).toEqual([50, 50]);
  expect(equalParts(3)).toEqual([34, 33, 33]);
  expect(equalParts(4)).toEqual([25, 25, 25, 25]);
});
