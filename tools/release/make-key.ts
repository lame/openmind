import { randomBytes } from 'node:crypto';
import { existsSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { publicKeyOf } from '../../deploy/src/signature.ts';
import { createSeed, hidden, isReference } from './onepassword.ts';
import { isInsideRepository } from './parts.ts';
import { readSeed } from './seed.ts';

function seedTarget(seedFile: string, root: string): string {
  const full = resolve(seedFile);
  const parent = dirname(full);
  if (!existsSync(parent)) {
    throw new BrokenRelease(`The folder ${parent} does not exist.`);
  }
  const target = join(realpathSync(parent), basename(full));
  if (isInsideRepository(realpathSync(root), target)) {
    throw new BrokenRelease('The signing seed must stay outside the repository.');
  }
  return target;
}

function makeKeyFile(seedFile: string, root: string): void {
  const target = seedTarget(seedFile, root);
  const seed = randomBytes(32);
  const publicKey = publicKeyOf(seed);
  try {
    writeFileSync(target, seed.toString('base64url'), { flag: 'wx', mode: 0o600 });
  } catch {
    throw new BrokenRelease(`Could not create ${seedFile}. It may already exist.`);
  }
  console.log(publicKey);
}

function makeKeyInOnePassword(target: string, root: string): void {
  const seed = randomBytes(32);
  const publicKey = publicKeyOf(seed);
  const seedText = seed.toString('base64url');
  const reference = createSeed(target, seed);
  let readBack: Uint8Array;
  try {
    readBack = readSeed(reference, root);
  } catch (error) {
    const why = error instanceof BrokenRelease ? ` ${hidden(error.message, seedText)}` : '';
    throw new BrokenRelease(
      `The seed in ${reference} could not be read back.${why} Do not use this key; delete the item in 1Password and try again.`,
    );
  }
  if (publicKeyOf(readBack) !== publicKey) {
    throw new BrokenRelease(
      `The seed in ${reference} is not the one that was just made. Do not use this key; delete the item in 1Password and try again.`,
    );
  }
  console.log(publicKey);
  console.error(
    `The key is in 1Password. Sign with: npm run release:sign -- <folder> ${reference}`,
  );
}

function makeKey(target: string): void {
  const root = resolve(import.meta.dirname, '../..');
  if (isReference(target)) {
    makeKeyInOnePassword(target, root);
  } else {
    makeKeyFile(target, root);
  }
}

try {
  const [target, ...extra] = process.argv.slice(2);
  if (target === undefined || extra.length > 0) {
    throw new BrokenRelease('Usage: node tools/release/make-key.ts <op://vault/title | seed-file>');
  }
  makeKey(target);
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
