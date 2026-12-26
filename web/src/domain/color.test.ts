import { expect, it } from 'vitest';
import { readableOn } from './color.ts';

it('keeps a colour that can be read', () => {
  expect(readableOn('#884422', '#fdfcfa')).toBe('#884422');
});

it('finds a darker shade for light paper, and a lighter one for dark paper', () => {
  expect(readableOn('#ffcc00', '#fdfcfa')).toBe('#8c7000');
  expect(readableOn('#884422', '#17191c')).toBe('#ac7c64');
});

it('leaves out what is not a colour', () => {
  expect(readableOn('red; x', '#fdfcfa')).toBeUndefined();
});
