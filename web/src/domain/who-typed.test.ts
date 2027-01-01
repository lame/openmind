import { expect, it } from 'vitest';
import { whoTyped } from './who-typed.ts';

const nobody = { given: '', family: '', email: '', phone: '' };

it('reads a name, an address or a number from what was typed to find someone', () => {
  expect(whoTyped(' eve  hill ives ')).toEqual({ ...nobody, given: 'Eve', family: 'Hill Ives' });
  expect(whoTyped('McCoy')).toEqual({ ...nobody, given: 'McCoy' });
  expect(whoTyped('eve@example.com')).toEqual({ ...nobody, email: 'eve@example.com' });
  expect(whoTyped('+1 (305) 555-0123')).toEqual({ ...nobody, phone: '+1 (305) 555-0123' });
  expect(whoTyped('')).toEqual(nobody);
});
