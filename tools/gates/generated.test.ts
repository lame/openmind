import { expect, it } from 'vitest';
import { readFiles, staleFiles } from './generated.ts';

it('names each file that is missing or different', () => {
  const made = readFiles('{"a":"1","b":"2","c":"3"}');
  const onDisk = new Map([
    ['a', '1'],
    ['b', 'old'],
  ]);
  expect(staleFiles(made, (path) => onDisk.get(path) ?? null)).toEqual([
    'b is out of date: run npm run gen',
    'c is out of date: run npm run gen',
  ]);
});

it('refuses an answer of another shape', () => {
  for (const json of ['null', '1', '{"a":1}']) {
    expect(() => readFiles(json)).toThrow();
  }
});
