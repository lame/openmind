import { expect, it } from 'vitest';
import { guide } from '../../web/developers.ts';
import { readProblems } from './problems.ts';

const files = guide();
const textOf = (path: string): string => files.get(path) ?? '';
const words = ['llms.txt', 'developers/sites.md', 'developers/sdk.md'].map(textOf).join('\n');
/** Made by the instance itself, from what the studio wrote. */
const STUDIO = '/developers/studio.json';

it('names only files that are there, and only calls that a website may make', () => {
  const named = words.match(/\/(?:developers|openapi)[\w./-]*\w/g) ?? [];
  const known = [...files.keys()].map((path) => `/${path}`);
  expect(named.filter((path) => path !== STUDIO && !known.includes(path))).toEqual([]);
  expect(named).toContain(STUDIO);

  const api = textOf('developers/sites-openapi.json');
  const calls = words.match(/\/api\/v1[\w/-]*\w/g) ?? [];
  expect(calls.length).toBeGreaterThan(5);
  expect(calls.filter((path) => !api.includes(`"${path}":`))).toEqual([]);
});

it('stays short enough to be read whole, with an example', () => {
  const read = [words, textOf('developers/problems.json'), textOf('developers/examples/class.js')];
  // About four letters for each token, and room for the facts of a studio: 20,000 in all.
  expect(read.join('').length).toBeLessThan(52_000);
});

it('has a sentence in every language for each code, and explains each thing to do', () => {
  const list = readProblems(textOf('developers/problems.json'));
  const explained = list.next.filter((one) => one.do.length > 0).map((one) => one.next);
  for (const one of list.codes) {
    expect(explained, one.code).toContain(one.next);
    expect(JSON.stringify(one), one.code).toMatch(/"say":\{"en":"[^"]+","es":"[^"]+"\}/);
  }
});
