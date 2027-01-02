import { expect, it } from 'vitest';
import { sideBySide } from './side-by-side.ts';

const span = (from: number, to: number) => ({ from, to });

it('has no lanes for no spans', () => {
  expect(sideBySide([])).toEqual([]);
});

it('puts one span in the only lane', () => {
  expect(sideBySide([span(540, 600)])).toEqual([{ lane: 0, lanes: 1 }]);
});

it('puts two that only touch in the same lane', () => {
  expect(sideBySide([span(540, 600), span(600, 660)])).toEqual([
    { lane: 0, lanes: 1 },
    { lane: 0, lanes: 1 },
  ]);
});

it('puts three that overlap at once in three lanes', () => {
  expect(sideBySide([span(540, 600), span(560, 620), span(580, 640)])).toEqual([
    { lane: 0, lanes: 3 },
    { lane: 1, lanes: 3 },
    { lane: 2, lanes: 3 },
  ]);
});

it('gives a chain the same lanes and puts the last one back in the first', () => {
  const spans = [span(540, 630), span(570, 690), span(630, 660)];
  expect(sideBySide(spans)).toEqual([
    { lane: 0, lanes: 2 },
    { lane: 1, lanes: 2 },
    { lane: 0, lanes: 2 },
  ]);
});

it('gives each group on a day the lanes that it needs', () => {
  const spans = [span(540, 600), span(570, 630), span(700, 760), span(730, 790), span(760, 800)];
  expect(sideBySide(spans)).toEqual([
    { lane: 0, lanes: 2 },
    { lane: 1, lanes: 2 },
    { lane: 0, lanes: 2 },
    { lane: 1, lanes: 2 },
    { lane: 0, lanes: 2 },
  ]);
});

it('keeps the order that was given and puts the longer one first when they start together', () => {
  expect(sideBySide([span(540, 700), span(540, 600)])).toEqual([
    { lane: 0, lanes: 2 },
    { lane: 1, lanes: 2 },
  ]);
  expect(sideBySide([span(540, 600), span(540, 700)])).toEqual([
    { lane: 1, lanes: 2 },
    { lane: 0, lanes: 2 },
  ]);
});
