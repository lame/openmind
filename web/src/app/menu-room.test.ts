import { expect, it } from 'vitest';
import { howMany } from './menu-room.ts';

it('shows all groups that have room, and else leaves some for the button', () => {
  const widths = [60, 60, 60, 60];
  expect(howMany(widths, 50, 240)).toBe(4);
  expect(howMany(widths, 50, 239), 'the button takes the place of one').toBe(3);
  expect(howMany(widths, 50, 229)).toBe(2);
  expect(howMany(widths, 50, 40)).toBe(0);
  expect(howMany([], 50, 0)).toBe(0);
});
