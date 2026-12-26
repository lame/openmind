import { expect, it } from 'vitest';
import { pickLanguage } from './messages.ts';

it("follows the reader's list of languages", () => {
  expect(pickLanguage(['es-US', 'en'])).toBe('es');
  expect(pickLanguage(['fr', 'en-GB', 'es'])).toBe('en');
  expect(pickLanguage(['fr'])).toBe('en');
  expect(pickLanguage([])).toBe('en');
});
