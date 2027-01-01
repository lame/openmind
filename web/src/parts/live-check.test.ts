import { expect, it } from 'vitest';
import { placesOf } from './live-check.ts';

const places = (field: string, names: string[], marks = {}, exact = field) =>
  placesOf({ field, exact }, names, marks);

it('finds the field with the name that the server uses', () => {
  expect(places('email', ['email', 'name'])).toEqual(['email']);
  expect(places('copy.name', ['en.name', 'copy.es.name'], {}, 'copy.es.name')).toEqual([
    'copy.es.name',
  ]);
});

it('follows what the form says first', () => {
  expect(
    places('starts_at', ['day', 'time', 'starts_at'], {
      starts_at: ['day', 'time'],
    }),
  ).toEqual(['day', 'time']);
  expect(places('hours.from', ['day'], { hours: ['day'] })).toEqual(['day']);
});

it('finds the one that ends in the same way, if there is only one', () => {
  expect(places('plan.title', ['title', 'text'])).toEqual(['title']);
  expect(places('plan.title', ['task.title'])).toEqual(['task.title']);
  expect(places('copy.name', ['en.name', 'es.name'], {}, 'copy.es.name')).toEqual(['es.name']);
  expect(places('copy.name', ['en.name', 'es.name'])).toEqual([]);
});

it('takes the field around it, and nothing where there is none', () => {
  expect(places('address.lines', ['address'])).toEqual(['address']);
  expect(places('version', ['name'])).toEqual([]);
});
