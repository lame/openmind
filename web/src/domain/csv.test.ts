import { expect, it } from 'vitest';
import { csvOf } from './csv.ts';

it('writes a table with one line for each row', () => {
  expect(
    csvOf([
      ['Person', 'Hours'],
      ['Ana Díaz', '1.5'],
    ]),
  ).toBe('\uFEFFPerson,Hours\r\nAna Díaz,1.5\r\n');
});

it.each([
  ['a comma', 'a, b', '"a, b"'],
  ['a quote', 'the "big" mat', '"the ""big"" mat"'],
  ['a second line', 'one\ntwo', '"one\ntwo"'],
  ['what would run', '=1+1', "'=1+1"],
  ['a sum that begins like an amount', '-1+1', "'-1+1"],
  ['an amount below zero, as a number,', '-10.50', '-10.50'],
  ['what would run, with a comma', '@a,b', `"'@a,b"`],
])('keeps %s in its cell', (_, text, written) => {
  expect(csvOf([[text]])).toBe(`\uFEFF${written}\r\n`);
});
