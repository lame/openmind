import { expect, it } from 'vitest';
import { isFound, isMeant, parted } from './find.ts';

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

it('finds what begins with each word, also for more than one of it', () => {
  const texts = ['Booking rules', 'How early to book, waitlists', 'fee'];
  expect(isMeant('fees', texts)).toBe(true);
  expect(isMeant('wait BOOKINGS', texts)).toBe(true);
  expect(isMeant('ai', texts)).toBe(false);
  expect(isMeant('', texts)).toBe(true);
  expect(isMeant('boletines', ['Boletín'])).toBe(true);
  expect(isMeant('sms', ['SMS'])).toBe(true);
});
