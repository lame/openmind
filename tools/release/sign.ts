import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { MANIFEST, openRelease, packRelease } from '../../deploy/src/release.ts';
import { publicKeyOf, sign } from '../../deploy/src/signature.ts';
import type { Files } from '../../deploy/src/tar.ts';
import { TRUSTED_KEYS } from '../../deploy/src/trusted-keys.ts';
import { isReference } from './onepassword.ts';
import { checkSigningKey } from './parts.ts';
import { readSeed } from './seed.ts';

interface Parts {
  readonly manifestBytes: Uint8Array;
  readonly files: Files;
}

function readTree(dir: string, rel: string, into: Map<string, Uint8Array>): void {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = rel === '' ? entry.name : `${rel}/${entry.name}`;
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      readTree(full, path, into);
    } else if (entry.isFile()) {
      into.set(path, readFileSync(full));
    }
  }
}

function folderEntries(folder: string): Files {
  const entries = new Map<string, Uint8Array>();
  readTree(folder, '', entries);
  return entries;
}

function readFolder(folder: string): Parts {
  const entries = folderEntries(folder);
  const manifestBytes = entries.get(MANIFEST);
  if (manifestBytes === undefined) {
    throw new BrokenRelease('The folder has no manifest.json. Run npm run release:pack first.');
  }
  const files = new Map(entries);
  files.delete(MANIFEST);
  return { manifestBytes, files };
}

function signFolder(folderArg: string, seedFrom: string, trial: boolean): void {
  if (trial && isReference(seedFrom)) {
    throw new BrokenRelease('A trial is signed with a throwaway key from a file.');
  }
  const root = resolve(import.meta.dirname, '../..');
  const folder = resolve(folderArg);
  const { manifestBytes, files } = readFolder(folder);
  const seed = readSeed(seedFrom, root);
  const signature = sign(manifestBytes, seed);
  const archive = packRelease({ manifest: manifestBytes, files }, signature);
  // Opened as an installer does, which checks every file, before there is a package to give away.
  const publicKey = publicKeyOf(seed);
  checkSigningKey(TRUSTED_KEYS, publicKey, trial);
  const keys = [{ name: 'the signing key', public_key: publicKey }];
  const { manifest } = openRelease(archive, keys);
  const archivePath = trial
    ? join(root, 'target/trial', `openmind-${manifest.version}.tar.gz`)
    : join(dirname(folder), `openmind-${manifest.version}.tar.gz`);
  if (trial) {
    mkdirSync(dirname(archivePath), { recursive: true });
  }
  writeFileSync(archivePath, archive);
  const shown = relative(process.cwd(), archivePath);
  console.log(`Wrote ${shown === '' ? archivePath : shown} with ${files.size} files.`);
  if (trial) {
    console.log('A trial. Do not publish it.');
  }
}

function parseArgs(args: readonly string[]): {
  readonly folder: string;
  readonly seedFrom: string;
  readonly trial: boolean;
} {
  const [folder, seedFrom, trialFlag, ...extra] = args;
  if (
    folder === undefined ||
    seedFrom === undefined ||
    extra.length > 0 ||
    (trialFlag !== undefined && trialFlag !== '--trial')
  ) {
    throw new BrokenRelease(
      'Usage: node tools/release/sign.ts <folder> <op://vault/item/seed | seed-file> [--trial]',
    );
  }
  return { folder, seedFrom, trial: trialFlag === '--trial' };
}

try {
  const { folder, seedFrom, trial } = parseArgs(process.argv.slice(2));
  signFolder(folder, seedFrom, trial);
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
