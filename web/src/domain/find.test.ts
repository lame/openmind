import { expect, it } from 'vitest';
import { isFound, parted } from './find.ts';

it('finds every word, in any order and without accents', () => {
  const texts = ['Morning light', 'props', 'Un cuarto pequeño'];
  expect(isFound('', texts)).toBe(true);
  expect(isFound('  LIGHT pequeno ', texts)).toBe(true);
  expect(isFound('props, morning,', texts)).toBe(true);
  expect(isFound('light evening', texts)).toBe(false);
});

it('parts tags at their commas', () => {
  expect(parted(' props, morning light ,, ')).toEqual(['props', 'morning light']);
  expect(parted('n\u0303andu')).toEqual(['ñandu']);
});
