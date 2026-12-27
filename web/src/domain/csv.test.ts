import { expect, it } from 'vitest';
import cells from '../../../crates/core/src/import/csv_cells.json' with { type: 'json' };
import { csvOf } from './csv.ts';

it('writes a table with one line for each row', () => {
  expect(
    csvOf([
      ['Person', 'Hours'],
      ['Ana Díaz', '1.5'],
    ]),
  ).toBe('\uFEFFPerson,Hours\r\nAna Díaz,1.5\r\n');
});

it.each(cells)('keeps %j in its cell', (text, written) => {
  expect(csvOf([[text]])).toBe(`\uFEFF${written}\r\n`);
});
