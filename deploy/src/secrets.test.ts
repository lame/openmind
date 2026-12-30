import { describe, expect, it } from 'vitest';
import { makeRootSecret, makeSetupCode, SETUP_ALPHABET } from './secrets.ts';
import { createFakeWorld } from './testing.ts';

describe('secrets', () => {
  it('makes a 43 character root secret and a grouped setup code from the alphabet', () => {
    const fake = createFakeWorld();
    const root = makeRootSecret(fake);
    expect(root).toMatch(/^[A-Za-z0-9_-]{43}$/u);
    const code = makeSetupCode(fake);
    expect(code).toMatch(/^[a-z2-9]{4}(?:-[a-z2-9]{4}){5}$/u);
    const letters = code.split('-').join('');
    expect(letters).toHaveLength(24);
    for (const letter of letters) {
      expect(SETUP_ALPHABET.includes(letter)).toBe(true);
    }
    expect(makeSetupCode(fake)).not.toBe(code);
    expect(SETUP_ALPHABET).not.toMatch(/[il01]/u);
  });
});
