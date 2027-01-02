import { expect, it } from 'vitest';
import { isArrow, stopAfter, type Stop } from './arrows.ts';

const head = (id: string, column: number, at = 0): Stop => ({ id, column, at, isHead: true });
const one = (id: string, column: number, at: number): Stop => ({
  id,
  column,
  at,
  isHead: false,
});

it('knows the arrow keys', () => {
  expect(['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Enter'].map(isArrow)).toEqual([
    true,
    true,
    true,
    true,
    false,
  ]);
});

it('goes up and down a column by at, then by the order given', () => {
  const stops = [head('mon', 0), one('second', 0, 2), one('first', 0, 1)];
  expect(stopAfter('ArrowDown', 'mon', stops)).toBe('first');
  expect(stopAfter('ArrowDown', 'first', stops)).toBe('second');
  expect(stopAfter('ArrowUp', 'second', stops)).toBe('first');
  expect(stopAfter('ArrowUp', 'first', stops)).toBe('mon');
  expect(stopAfter('ArrowDown', 'second', stops)).toBeUndefined();
  expect(stopAfter('ArrowUp', 'mon', stops)).toBeUndefined();
});

it('keeps the order given when two stops have the same at', () => {
  const stops = [head('mon', 0), one('x', 0, 1), one('y', 0, 1)];
  expect(stopAfter('ArrowDown', 'x', stops)).toBe('y');
  expect(stopAfter('ArrowUp', 'y', stops)).toBe('x');
});

it('goes a week down or up at the ends of a column', () => {
  const stops = [head('mon', 0), one('late', 0, 2), head('next-mon', 7), one('next-late', 7, 2)];
  expect(stopAfter('ArrowDown', 'late', stops, 7)).toBe('next-mon');
  expect(stopAfter('ArrowUp', 'next-mon', stops, 7)).toBe('late');
  expect(stopAfter('ArrowDown', 'next-late', stops, 7)).toBeUndefined();
  expect(stopAfter('ArrowUp', 'mon', stops, 7)).toBeUndefined();
  expect(stopAfter('ArrowUp', 'next-mon', [head('mon', 0), head('next-mon', 7)], 7)).toBe('mon');
  expect(stopAfter('ArrowDown', 'late', [head('mon', 0), one('late', 0, 2)], 7)).toBeUndefined();
});

it('goes left and right to the nearest column with the same kind of stop', () => {
  const stops = [
    head('mon', 0),
    one('only', 1, 4),
    head('tue', 2),
    one('a', 2, 3),
    one('b', 2, 7),
    head('wed', 4),
    one('c', 4, 5),
  ];
  expect(stopAfter('ArrowRight', 'mon', stops)).toBe('tue');
  expect(stopAfter('ArrowLeft', 'tue', stops)).toBe('mon');
  expect(stopAfter('ArrowRight', 'only', stops)).toBe('a');
  expect(stopAfter('ArrowLeft', 'a', stops)).toBe('only');
  expect(stopAfter('ArrowLeft', 'c', stops)).toBe('a');
  expect(stopAfter('ArrowLeft', 'only', stops)).toBeUndefined();
  expect(stopAfter('ArrowLeft', 'mon', stops)).toBeUndefined();
  expect(stopAfter('ArrowRight', 'wed', stops)).toBeUndefined();
});

it('chooses the nearest at, and the earlier one when two are equally near', () => {
  const stops = [
    head('h0', 0),
    one('here', 0, 5),
    head('h1', 2),
    one('earlier', 2, 3),
    one('later', 2, 7),
  ];
  expect(stopAfter('ArrowRight', 'here', stops)).toBe('earlier');
});

it('finds nothing from an unknown stop', () => {
  const stops = [head('mon', 0), one('a', 0, 1)];
  expect(stopAfter('ArrowDown', 'nobody', stops)).toBeUndefined();
});
