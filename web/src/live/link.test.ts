import { expect, it } from 'vitest';
import { leftText, linkIn } from './link.ts';

it('finds the link in the address, and the wish not to come', () => {
  expect(linkIn('#abc.def')).toEqual({ link: 'abc.def', wantsToStop: false });
  expect(linkIn('#abc.def&stop=1')).toEqual({ link: 'abc.def', wantsToStop: true });
  expect(linkIn('')).toBeNull();
  expect(linkIn('#')).toBeNull();
});

it('says how long it is still, in the two largest units', () => {
  const minute = 60_000;
  expect(leftText(-5, 'en')).toBe('1 minute');
  expect(leftText(12.9 * minute, 'en')).toBe('12 minutes');
  expect(leftText(60 * minute, 'en')).toBe('1 hour');
  expect(leftText((26 * 60 + 5) * minute, 'en')).toBe('1 day and 2 hours');
  expect(leftText(61 * minute, 'es')).toBe('1 hora y 1 minuto');
});
