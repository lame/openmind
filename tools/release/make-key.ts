import { randomBytes } from 'node:crypto';
import { existsSync, realpathSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { publicKeyOf } from '../../deploy/src/signature.ts';
import { isInsideRepository } from './parts.ts';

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

function makeKey(seedFile: string): void {
  const root = resolve(import.meta.dirname, '../..');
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

try {
  const [seedFile, ...extra] = process.argv.slice(2);
  if (seedFile === undefined || extra.length > 0) {
    throw new BrokenRelease('Usage: node tools/release/make-key.ts <seed-file>');
  }
  makeKey(seedFile);
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
