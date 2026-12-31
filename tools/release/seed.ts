import { existsSync, readFileSync, realpathSync, statSync } from 'node:fs';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isReference, readSeedItem, type Op } from './onepassword.ts';
import { isInsideRepository } from './parts.ts';

function seedFromFile(seedFile: string, root: string): string {
  if (!existsSync(seedFile)) {
    throw new BrokenRelease(`${seedFile} does not exist.`);
  }
  const full = realpathSync(seedFile);
  if (isInsideRepository(realpathSync(root), full)) {
    throw new BrokenRelease('The signing seed must stay outside the repository.');
  }
  if (process.platform !== 'win32' && (statSync(full).mode & 0o077) !== 0) {
    throw new BrokenRelease('Other people can read the seed file. Run chmod 600 on it first.');
  }
  return readFileSync(full, 'utf8').trim();
}

function seedBytes(text: string): Uint8Array {
  if (!/^[A-Za-z0-9_-]{43}$/u.test(text)) {
    throw new BrokenRelease('The signing seed must be 32 bytes in base64url.');
  }
  return Buffer.from(text, 'base64url');
}

/** Reads the signing seed from 1Password or from a file outside the repository. */
export function readSeed(from: string, root: string, op?: Op): Uint8Array {
  const text = isReference(from) ? readSeedItem(from, op) : seedFromFile(from, root);
  return seedBytes(text);
}
