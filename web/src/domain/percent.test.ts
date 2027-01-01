import { expect, it } from 'vitest';
import { bpsOf, equalParts, millionthsOf, toBps } from './percent.ts';

it('reads percents, and gives 0 for what is none', () => {
  expect(['50', '33.33', '', 'half', '-5', '101'].map(toBps)).toEqual([5000, 3333, 0, 0, 0, 0]);
});

it('shares the whole', () => {
  expect(equalParts(2)).toEqual([50, 50]);
  expect(equalParts(3)).toEqual([34, 33, 33]);
  expect(equalParts(4)).toEqual([25, 25, 25, 25]);
});

it('reads the percents that money hangs on digit by digit', () => {
  expect(['12.5', '1,15', '100', '0.07'].map(bpsOf)).toEqual([1_250, 115, 10_000, 7]);
  expect(['8.875', '7', '100'].map(millionthsOf)).toEqual([88_750, 70_000, 1_000_000]);
  for (const no of ['', '100.01', '1.005', '-1', 'half']) {
    expect(bpsOf(no)).toBeNull();
  }
});
