import { expect, it } from 'vitest';
import { hoursAsNumber, hoursText, hoursTyped, lengthText, minutesOf } from './hours.ts';

it('reads hours with a point or a comma', () => {
  expect(['1', '1.5', '0,25', '200', '1.75'].map(minutesOf)).toEqual([60, 90, 15, 12_000, 105]);
});

it('reads hours and minutes as people write them', () => {
  const typed = [
    '1:45',
    '0:07',
    ' 1 h 45 min ',
    '2h',
    '45 min',
    '50m',
    '1 h 5',
    '1 hora 5 minutos',
  ];
  const units = ['1.5 h', '1,5 horas', '1 hr 5 mins'];
  expect(units.map(minutesOf)).toEqual([90, 90, 65]);
  expect(typed.map(minutesOf)).toEqual([105, 7, 105, 120, 45, 50, 65, 65]);
});

it('takes nothing that is no time', () => {
  const typed = ['', '0', '-1', '1:3', '1:75', '0:00', 'two', '1.755', 'h', 'min', '1 h h'];
  expect(typed.map(minutesOf)).toEqual(typed.map(() => null));
});

it('gives back what was typed', () => {
  const all = [7, 15, 20, 90, 12_000];
  expect(all.map((minutes) => minutesOf(hoursTyped(minutes)))).toEqual(all);
  expect([hoursTyped(null), hoursTyped(65)]).toEqual(['', '1:05']);
});

it('writes a length to the minute', () => {
  expect([0, 7, 60, 105].map(lengthText)).toEqual(['0 min', '7 min', '1 h', '1 h 45 min']);
  expect([7, 105].map(hoursAsNumber)).toEqual(['0.12', '1.75']);
});

it('writes hours in the way of the language', () => {
  expect(hoursText(105, 'en')).toBe('1.75');
  expect(hoursText(105, 'es')).toBe('1,75');
  expect(hoursText(60, 'en')).toBe('1');
});
