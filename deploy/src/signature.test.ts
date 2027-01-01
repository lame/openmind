import { ml_dsa87 } from '@noble/post-quantum/ml-dsa.js';
import { describe, expect, it } from 'vitest';
import { BrokenRelease } from './broken.ts';
import { CONTEXT, isPublicKey, publicKeyOf, sign, signedBy, type TrustedKey } from './signature.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);
const seedOf = (fill: number): Uint8Array => new Uint8Array(32).fill(fill);

const SEED = seedOf(1);
const OTHER_SEED = seedOf(2);
const PUBLIC = publicKeyOf(SEED);
const KEY: TrustedKey = { name: 'test key', public_key: PUBLIC };
const OTHER_KEY: TrustedKey = { name: 'other key', public_key: publicKeyOf(OTHER_SEED) };
const MANIFEST = encode('{"format":1}');

describe('signature', () => {
  it('signs and checks a manifest with the release context', () => {
    expect(CONTEXT).toEqual(encode('openmind release 1'));
    expect(Buffer.from(PUBLIC, 'base64url').length).toBe(2592);
    const signature = sign(MANIFEST, SEED);
    expect(Buffer.from(signature, 'base64url').length).toBe(4627);
    expect(signature).toBe(sign(MANIFEST, SEED));
    expect(signedBy(MANIFEST, signature, [KEY])).toBe('test key');
    expect(signedBy(MANIFEST, signature, [OTHER_KEY, KEY])).toBe('test key');
  });

  it('refuses a changed manifest, another key, or a key not trusted', () => {
    const signature = sign(MANIFEST, SEED);
    expect(signedBy(encode('{"format":2}'), signature, [KEY])).toBeNull();
    expect(signedBy(MANIFEST, signature, [OTHER_KEY])).toBeNull();
  });

  it('refuses a signature made without the release context', () => {
    const { secretKey } = ml_dsa87.keygen(SEED);
    const plain = Buffer.from(ml_dsa87.sign(MANIFEST, secretKey)).toString('base64url');
    expect(signedBy(MANIFEST, plain, [KEY])).toBeNull();
    const empty = Buffer.from(
      ml_dsa87.sign(MANIFEST, secretKey, { context: new Uint8Array() }),
    ).toString('base64url');
    expect(signedBy(MANIFEST, empty, [KEY])).toBeNull();
    const wrong = Buffer.from(
      ml_dsa87.sign(MANIFEST, secretKey, { context: encode('openmind other 1') }),
    ).toString('base64url');
    expect(signedBy(MANIFEST, wrong, [KEY])).toBeNull();
  });

  it('answers null for a signature or key of a wrong length or alphabet, and never throws', () => {
    const signature = sign(MANIFEST, SEED);
    const changed = `${signature.startsWith('A') ? 'B' : 'A'}${signature.slice(1)}`;
    const badAlphabet = `${signature.slice(0, -1)}+`;
    const shortKey: TrustedKey = {
      name: 'short key',
      public_key: PUBLIC.slice(0, -1),
    };
    const badKey: TrustedKey = { name: 'bad key', public_key: 'not-a-key!' };
    expect(signedBy(MANIFEST, changed, [KEY])).toBeNull();
    expect(signedBy(MANIFEST, badAlphabet, [KEY])).toBeNull();
    expect(signedBy(MANIFEST, 'short', [KEY])).toBeNull();
    expect(signedBy(MANIFEST, signature, [shortKey])).toBeNull();
    expect(signedBy(MANIFEST, signature, [badKey])).toBeNull();
    expect(signedBy(MANIFEST, '!!!', [badKey])).toBeNull();
    expect(() => signedBy(MANIFEST, '!!!', [badKey])).not.toThrow();
  });

  it('tells a whole public key from a shortened or malformed one', () => {
    expect(isPublicKey(PUBLIC)).toBe(true);
    expect(isPublicKey(PUBLIC.slice(0, -1))).toBe(false);
    expect(isPublicKey('not-a-key!')).toBe(false);
    expect(isPublicKey('')).toBe(false);
  });

  it('refuses a seed that is not 32 bytes', () => {
    expect(() => publicKeyOf(new Uint8Array(31))).toThrow(BrokenRelease);
    expect(() => sign(MANIFEST, new Uint8Array(33))).toThrow(BrokenRelease);
  });
});
