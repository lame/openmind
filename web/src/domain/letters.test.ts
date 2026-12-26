import { expect, it } from 'vitest';
import { lengthOf, tagsIn } from './letters.ts';

// The numbers of these are the ones in the tests of `core::social`.
it('counts a text as each network does', () => {
  const pair = '👩‍👧';
  expect(lengthOf(pair, 'characters')).toBe(3);
  expect(lengthOf(pair, 'utf16')).toBe(5);
  expect(lengthOf(pair, 'bytes')).toBe(11);
  expect(lengthOf(pair, 'emoji_as_bytes')).toBe(11);
  expect(lengthOf('mañana', 'emoji_as_bytes')).toBe(6);
  expect(lengthOf('mañana', 'bytes')).toBe(7);
});

it('counts hashtags and names, and no address', () => {
  expect(tagsIn('#yoga, #postnatal and # alone', '#')).toBe(2);
  expect(tagsIn('write to ana@example.com or @ana', '@')).toBe(1);
});
