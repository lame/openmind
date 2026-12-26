import { expect, it } from 'vitest';
import { typed } from './typed.ts';

it('reads a form by the names of its fields', () => {
  const form = new FormData();
  form.append('name', '  Bea ');
  form.append('places', '12');
  form.append('minutes', 'an hour');
  form.append('day', 'monday');
  form.append('day', 'friday');
  form.append('empty', ' ');
  const it = typed(form);
  expect(it.text('name')).toBe('Bea');
  expect([it.number('places'), it.number('minutes')]).toEqual([12, 0]);
  expect(it.all('day')).toEqual(['monday', 'friday']);
  expect([it.maybe('empty'), it.maybe('missing'), it.maybe('name')]).toEqual([null, null, 'Bea']);
  expect([it.isOn('day'), it.isOn('draft')]).toEqual([true, false]);
});
