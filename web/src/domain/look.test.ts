import { expect, it, vi } from 'vitest';
import { fitting, folded, frameWidth, hasAddress, isCutIn } from './look.ts';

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

it('counts a line that ends early as a whole one', () => {
  expect(folded('Mon\nTue\nWed\nThu', 125)).toEqual({ shown: 'Mon\nTue\nWed\nThu', isCut: false });
  expect(folded('Mon\nTue\nWed\nThu', 100)).toEqual({ shown: 'Mon\nTue\nWed', isCut: true });
});

it('works in a browser that cannot tell letters apart', () => {
  vi.stubGlobal('Intl', {});
  expect(folded('Good 🌊 morning', 6)).toEqual({ shown: 'Good 🌊', isCut: true });
  vi.unstubAllGlobals();
});

it('shows only what a kind of post takes, and says why not the rest', () => {
  const picture = { media_type: 'image/png' };
  const film = { media_type: 'video/mp4' };
  const one = { kinds: 'pictures', least: 1, most: 1 } as const;
  expect(fitting([picture], one)).toEqual({ shown: [picture], misfits: [] });
  expect(fitting([], one).misfits).toEqual([
    { type: 'too_few_media', facts: { least: 1, now: 0 } },
  ]);
  expect(fitting([film, picture], one)).toEqual({
    shown: [picture],
    misfits: [
      { type: 'too_many_media', facts: { most: 1, now: 2 } },
      { type: 'video_not_possible', facts: { place: 1 } },
    ],
  });
  expect(fitting([picture], { ...one, kinds: 'videos' })).toEqual({
    shown: [],
    misfits: [{ type: 'picture_not_possible', facts: { place: 1 } }],
  });
  expect(fitting([picture], { kinds: 'pictures', least: 0, most: 0 })).toEqual({
    shown: [],
    misfits: [{ type: 'too_many_media', facts: { most: 0, now: 1 } }],
  });
  expect(fitting([film, picture], { kinds: 'either', least: 1, most: 9 }).misfits).toEqual([]);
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
  expect(hasAddress('Book at example.com/book')).toBe(true);
  expect(hasAddress('Book at bay.example.com.')).toBe(true);
  expect(hasAddress('Write to ana@example.com')).toBe(false);
  expect(hasAddress('Write to ana.diaz@bay.example.com')).toBe(false);
  expect(hasAddress('At 9.30/11.00, bring water.Come early')).toBe(false);
});
