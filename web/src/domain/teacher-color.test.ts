import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';
import { teacherColor } from './teacher-color.ts';

it('gives a teacher a colour by their place among all ids, in plain order', () => {
  const all = ['per_c', 'per_a', 'per_b'];
  expect(teacherColor('per_a', all)).toBe('var(--teacher-1)');
  expect(teacherColor('per_b', all)).toBe('var(--teacher-2)');
  expect(teacherColor('per_c', all)).toBe('var(--teacher-3)');
  expect(teacherColor('per_a', ['per_a', 'per_b', 'per_c'])).toBe('var(--teacher-1)');
});

it('starts again after the eighth colour and leaves out an unknown id', () => {
  const all = ['per_1', 'per_2', 'per_3', 'per_4', 'per_5', 'per_6', 'per_7', 'per_8', 'per_9'];
  expect(teacherColor('per_8', all)).toBe('var(--teacher-8)');
  expect(teacherColor('per_9', all)).toBe('var(--teacher-1)');
  expect(teacherColor('per_0', all)).toBeUndefined();
});

const tokens = readFileSync('web/src/ui/tokens.css', 'utf8');

const pairOf = (name: string): readonly [string, string] | undefined => {
  const line = tokens.split('\n').find((one) => one.trimStart().startsWith(`--${name}:`));
  const found = /light-dark\(([^,]+),\s*([^)]+)\)/.exec(line ?? '');
  if (found === null) {
    return undefined;
  }
  const [, light = '', dark = ''] = found;
  return [light.trim(), dark.trim()];
};

const pair = (name: string): readonly [string, string] => {
  const found = pairOf(name);
  if (found === undefined) {
    throw new Error(`--${name} is missing from tokens.css`);
  }
  return found;
};

const channels = (color: string): readonly [number, number, number] => {
  const found = /^#([\da-f]{2})([\da-f]{2})([\da-f]{2})$/i.exec(color);
  if (found === null) {
    throw new Error(`${color} is not a colour`);
  }
  const [, red = '', green = '', blue = ''] = found;
  return [parseInt(red, 16), parseInt(green, 16), parseInt(blue, 16)];
};

const luminance = (color: string): number => {
  const part = (channel: number): number => {
    const share = channel / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  };
  const [red, green, blue] = channels(color);
  return 0.2126 * part(red) + 0.7152 * part(green) + 0.0722 * part(blue);
};

const contrast = (one: string, other: string): number => {
  const [low = 0, high = 0] = [luminance(one), luminance(other)].sort((a, b) => a - b);
  return (high + 0.05) / (low + 0.05);
};

it('keeps each teacher colour at least three to one on the paper, in light and in dark', () => {
  const [lightPaper, darkPaper] = pair('paper');
  for (const name of [1, 2, 3, 4, 5, 6, 7, 8]) {
    const [light, dark] = pair(`teacher-${name}`);
    expect(contrast(light, lightPaper)).toBeGreaterThanOrEqual(3);
    expect(contrast(dark, darkPaper)).toBeGreaterThanOrEqual(3);
  }
});
