import type { World } from './world.ts';

/** The alphabet of a set-up code: friendly letters and digits, without look-alikes. */
export const SETUP_ALPHABET = 'abcdefghjkmnpqrstuvwxyz23456789';
const CODE_CHARS = 24;
const GROUP = 4;
const LIMIT = Math.floor(256 / SETUP_ALPHABET.length) * SETUP_ALPHABET.length;

function base64url(bytes: Uint8Array): string {
  return Buffer.from(bytes).toString('base64url');
}

/** A new root secret: 32 random bytes in base64url. */
export function makeRootSecret(world: World): string {
  return base64url(world.random(32));
}

/** Whether this can be a root secret at all. */
export function isRootSecret(text: string): boolean {
  return /^[\w-]{43}$/u.test(text);
}

function rawCode(world: World, count: number): string {
  const chars: string[] = [];
  let attempts = 0;
  while (chars.length < count && attempts < 12) {
    attempts += 1;
    for (const byte of world.random(count)) {
      if (byte < LIMIT && chars.length < count) {
        chars.push(SETUP_ALPHABET.charAt(byte % SETUP_ALPHABET.length));
      }
    }
  }
  if (chars.length < count) {
    throw new Error('Not enough random bytes to make a set-up code.');
  }
  return chars.join('');
}

/** A new set-up code: 24 characters in groups of 4, without modulo bias. */
export function makeSetupCode(world: World): string {
  const raw = rawCode(world, CODE_CHARS);
  const groups: string[] = [];
  for (let at = 0; at < raw.length; at += GROUP) {
    groups.push(raw.slice(at, at + GROUP));
  }
  return groups.join('-');
}
