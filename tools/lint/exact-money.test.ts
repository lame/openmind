import { ESLint } from 'eslint';
import { expect, it } from 'vitest';

// Typed rules read a file of the project. Its text is given here instead.
const PLACE = 'web/src/domain/gift.ts';
const RULE = 'openmind/exact-money';
const eslint = new ESLint({
  overrideConfig: { linterOptions: { reportUnusedDisableDirectives: 'off' } },
});

const HEAD = `import { type Cents, cents, minus } from './cents.ts';
export const amounts: readonly Cents[] = [];
export const [a, b, maybe, count] = [cents(1), cents(2), amounts[0], 3];
`;

async function found(code: string): Promise<number> {
  const [result] = await eslint.lintText(`${HEAD}${code}\n`, { filePath: PLACE });
  return result?.messages.filter(({ ruleId }) => ruleId === RULE).length ?? -1;
}

it('stops calculating with an amount as a plain number', { timeout: 60_000 }, async () => {
  for (const code of [
    'export const x = a + b;',
    'export const x = a * count;',
    'export const x = a / 100;',
    'export const x = (maybe ?? 0) - 1;',
    'export const x = -a;',
    'export let x = 0; x += a;',
    'export const x = Math.round(a);',
    'export const x = Math.min(...amounts);',
    'export const x = Number(a);',
    'export const x = a.toFixed(2);',
    'export const x = a.toLocaleString("en");',
    'export const x: number = a;',
    'const half = (one: number) => one / 2; export const x = half(a);',
    'export const x: { n: number } = { n: a };',
    'export const x = (): number => a;',
    'export const x = new Intl.NumberFormat("en").format(a);',
    'export const x = <T extends Cents>(one: T) => one / 2;',
  ]) {
    expect(await found(code), code).toBeGreaterThan(0);
  }
});

it('leaves the rest alone', { timeout: 60_000 }, async () => {
  for (const code of [
    'export const x = minus(a, b);',
    'export const x = a > b && a !== 0;',
    'export const x = count * 2 + Math.round(1.5);',
    'export const x = String(a);',
    'export const x: Cents | null = a;',
  ]) {
    expect(await found(code), code).toBe(0);
  }
});
