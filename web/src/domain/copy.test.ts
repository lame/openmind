import { expect, it } from 'vitest';
import { inLanguage } from './copy.ts';

it('falls back from the language to its kind to the one of the company', () => {
  const copy = { en: 'Flow', 'es-US': 'Yoga' };
  expect(inLanguage(copy, 'es', 'en')).toBe('Yoga');
  expect(inLanguage(copy, 'fr', 'en')).toBe('Flow');
  expect(inLanguage({ de: 'Fluss' }, 'fr', 'en')).toBe('Fluss');
  expect(inLanguage({}, 'fr', undefined)).toBeUndefined();
});
