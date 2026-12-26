import { expect, it } from 'vitest';
import { tagOf } from './tag.ts';

it.each([
  ['Door poster', 'door-poster'],
  ['  Año nuevo, 2027! ', 'ano-nuevo-2027'],
  ['instagram', 'instagram'],
  ['¡¿!', ''],
])('writes %j as %j', (name, tag) => {
  expect(tagOf(name)).toBe(tag);
});
