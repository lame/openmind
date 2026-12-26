import { expect, it } from 'vitest';
import { earlier, putBefore } from './order.ts';

it('puts one before another, or last', () => {
  expect(putBefore(['a', 'b'], 'c', (one) => one === 'b')).toEqual(['a', 'c', 'b']);
  expect(putBefore(['a', 'b'], 'c', (one) => one === 'x')).toEqual(['a', 'b', 'c']);
});

it('moves one a place earlier, and leaves the first where it is', () => {
  expect(earlier(['a', 'b', 'c'], 2)).toEqual(['a', 'c', 'b']);
  expect(earlier(['a', 'b', 'c'], 0)).toEqual(['a', 'b', 'c']);
});
