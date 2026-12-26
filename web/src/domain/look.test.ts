import { expect, it } from 'vitest';
import { folded, frameWidth, hasAddress, isCutIn } from './look.ts';

const FEED = { type: 'feed', narrowest: 80, widest: 191 } as const;
const tall = { width: 900, height: 1600 };
const square = { width: 1000, height: 1000 };

it('shows a text up to where the network folds it', () => {
  expect(folded('Good morning', null)).toEqual({ shown: 'Good morning', isCut: false });
  expect(folded('Good morning', 12)).toEqual({ shown: 'Good morning', isCut: false });
  expect(folded('Good morning', 5)).toEqual({ shown: 'Good', isCut: true });
  expect(folded('Good morning', 0)).toEqual({ shown: '', isCut: true });
  expect(folded('', 0)).toEqual({ shown: '', isCut: false });
});

it('never folds inside an emoji', () => {
  expect(folded('👩‍🍼👩‍🍼', 1).shown).toBe('👩‍🍼');
});

it('gives a picture its own shape, within what the feed takes', () => {
  expect(frameWidth(FEED, square)).toBe(100);
  expect(frameWidth(FEED, tall)).toBe(80);
  expect(frameWidth(FEED, { width: 3000, height: 1000 })).toBe(191);
  expect(frameWidth({ ...FEED, widest: null }, { width: 3000, height: 1000 })).toBe(300);
  expect(frameWidth({ type: 'screen', width: 56 }, square)).toBe(56);
});

it('knows what is cut at the edges', () => {
  expect(isCutIn(FEED, 100, square)).toBe(false);
  expect(isCutIn(FEED, 100, { width: 1001, height: 1000 })).toBe(false);
  expect(isCutIn(FEED, 80, tall)).toBe(true);
  expect(isCutIn({ type: 'screen', width: 56 }, 56, square)).toBe(false);
});

it('finds an address in a text', () => {
  expect(hasAddress('Book at https://example.com')).toBe(true);
  expect(hasAddress('Book at www.example.com')).toBe(true);
  expect(hasAddress('Write to ana@example.com')).toBe(false);
});
