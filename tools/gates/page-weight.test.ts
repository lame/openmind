import { readFileSync } from 'node:fs';
import { brotliCompressSync } from 'node:zlib';
import { build, type Rolldown } from 'vite';
import { beforeAll, expect, it, vi } from 'vitest';

type Chunk = Rolldown.OutputChunk;
let chunks: readonly Chunk[] = [];

beforeAll(async () => {
  // Or React comes with all that helps while one writes a page.
  vi.stubEnv('NODE_ENV', 'production');
  const made = await build({ root: 'web', logLevel: 'error', build: { write: false } });
  const outputs = [made].flat().flatMap((one) => ('output' in one ? one.output : []));
  chunks = outputs.filter((one) => one.type === 'chunk');
}, 60_000);

const named = (part: string): Chunk => {
  const found = chunks.filter(({ fileName, code }) => fileName.includes(part) && code !== '');
  expect(found).toHaveLength(1);
  return found[0] ?? expect.fail(part);
};
/** What comes with it, before anything of it runs. */
const withImports = (chunk: Chunk): Chunk[] => [
  chunk,
  ...chunk.imports.flatMap((file) => withImports(named(file))),
];
/** The texts of a language, in which these words stand. */
const textsWith = (words: string, name: string): Chunk[] =>
  chunks.filter(({ fileName, code }) => fileName.includes(`/${name}-`) && code.includes(words));
const weight = (all: readonly Chunk[]): number =>
  [...new Set(all)].reduce((sum, { code }) => sum + brotliCompressSync(code).length, 0);

it.each(['app', 'box'])('keeps the first load of the %s light', (page) => {
  const texts = textsWith('Tu cuenta', 'client');
  expect(texts).toHaveLength(1);
  // docs/design/07-frontend.md, "Speed targets". A page of its own adds a few to this.
  expect(weight([...withImports(named(`/${page}-`)), ...texts])).toBeLessThan(150_000);
});

it('keeps the live page light, before the meeting kit comes', () => {
  const texts = textsWith('Abriendo la sala', 'room');
  expect(texts).toHaveLength(1);
  const first = withImports(named('/live-'));
  expect(weight([...first, ...texts])).toBeLessThan(120_000);
  // The kit is a file of its own, so none of it is in ours.
  expect(first.filter(({ code }) => code.includes('RealtimeKitClient=function'))).toEqual([]);
});

it('gives no one the texts of the other language, or those of the staff', () => {
  const first = withImports(named('/app-'));
  const board = readFileSync('web/src/i18n/texts/board.ts', 'utf8');
  expect(board).toContain('Filas y tipos');
  for (const words of ['Tu cuenta', 'Your account', 'Filas y tipos']) {
    expect(first.filter(({ code }) => code.includes(words))).toEqual([]);
  }
  const [spanish] = textsWith('Tu cuenta', 'client');
  expect(spanish?.code).not.toContain('Your account');
  expect(spanish?.code).not.toContain('Filas y tipos');
  expect(textsWith('Filas y tipos', 'staff')).toHaveLength(1);
});
