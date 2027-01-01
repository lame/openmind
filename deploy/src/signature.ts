import { ml_dsa87 } from '@noble/post-quantum/ml-dsa.js';
import { BrokenRelease } from './broken.ts';

/** The bytes signed beside a manifest, so a signature for something else never fits. */
export const CONTEXT: Uint8Array = new TextEncoder().encode('openmind release 1');

/** A public key that the installer trusts, and the name of who holds it. */
export interface TrustedKey {
  readonly name: string;
  readonly public_key: string;
}

const SEED_BYTES = 32;
const PUBLIC_KEY_BYTES = 2592;
const SIGNATURE_BYTES = 4627;
const BASE64URL = /^[A-Za-z0-9_-]+$/u;

function keyPair(seed: Uint8Array): ReturnType<typeof ml_dsa87.keygen> {
  if (seed.length !== SEED_BYTES) {
    throw new BrokenRelease('The signing seed must be 32 bytes.');
  }
  return ml_dsa87.keygen(seed);
}

/** The public key for a seed, in base64url. */
export function publicKeyOf(seed: Uint8Array): string {
  return Buffer.from(keyPair(seed).publicKey).toString('base64url');
}

/** Signs a manifest with a seed, in base64url. */
export function sign(manifest: Uint8Array, seed: Uint8Array): string {
  const { secretKey } = keyPair(seed);
  const signature = ml_dsa87.sign(manifest, secretKey, {
    context: CONTEXT,
    extraEntropy: false,
  });
  return Buffer.from(signature).toString('base64url');
}

function decodeBase64Url(text: string, length: number): Uint8Array | null {
  if (!BASE64URL.test(text)) {
    return null;
  }
  const bytes = Buffer.from(text, 'base64url');
  if (bytes.length !== length || bytes.toString('base64url') !== text) {
    return null;
  }
  return bytes;
}

/** True for a whole public key in base64url, as publicKeyOf gives it. */
export function isPublicKey(text: string): boolean {
  return decodeBase64Url(text, PUBLIC_KEY_BYTES) !== null;
}

function verifies(manifest: Uint8Array, signature: Uint8Array, publicKey: Uint8Array): boolean {
  try {
    return ml_dsa87.verify(signature, manifest, publicKey, { context: CONTEXT });
  } catch {
    return false;
  }
}

/** The trusted key that signed the manifest, or null when none did. */
export function signedKey(
  manifest: Uint8Array,
  signature: string,
  keys: readonly TrustedKey[],
): TrustedKey | null {
  const sig = decodeBase64Url(signature, SIGNATURE_BYTES);
  if (sig === null) {
    return null;
  }
  for (const key of keys) {
    const publicKey = decodeBase64Url(key.public_key, PUBLIC_KEY_BYTES);
    if (publicKey === null) {
      continue;
    }
    if (verifies(manifest, sig, publicKey)) {
      return key;
    }
  }
  return null;
}

/** The name of the trusted key that signed the manifest, or null when no key did. */
export function signedBy(
  manifest: Uint8Array,
  signature: string,
  keys: readonly TrustedKey[],
): string | null {
  return signedKey(manifest, signature, keys)?.name ?? null;
}
