import {
  existsSync,
  readdirSync,
  readFileSync,
  realpathSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { MANIFEST, openRelease, packRelease } from '../../deploy/src/release.ts';
import { publicKeyOf, sign } from '../../deploy/src/signature.ts';
import type { Files } from '../../deploy/src/tar.ts';
import { isInsideRepository } from './parts.ts';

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

function readSeed(seedFile: string, root: string): Uint8Array {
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
  const text = readFileSync(full, 'utf8').trim();
  if (!/^[A-Za-z0-9_-]{43}$/u.test(text)) {
    throw new BrokenRelease('The seed file must hold 32 bytes in base64url.');
  }
  return Buffer.from(text, 'base64url');
}

function signFolder(folderArg: string, seedFile: string): void {
  const root = resolve(import.meta.dirname, '../..');
  const seed = readSeed(seedFile, root);
  const folder = resolve(folderArg);
  const { manifestBytes, files } = readFolder(folder);
  const signature = sign(manifestBytes, seed);
  const archive = packRelease({ manifest: manifestBytes, files }, signature);
  // Opened as an installer does, which checks every file, before there is a package to give away.
  const keys = [{ name: 'the signing key', public_key: publicKeyOf(seed) }];
  const { manifest } = openRelease(archive, keys);
  const archivePath = join(dirname(folder), `openmind-${manifest.version}.tar.gz`);
  writeFileSync(archivePath, archive);
  const shown = relative(process.cwd(), archivePath);
  console.log(`Wrote ${shown === '' ? archivePath : shown} with ${files.size} files.`);
}

try {
  const [folder, seedFile, ...extra] = process.argv.slice(2);
  if (folder === undefined || seedFile === undefined || extra.length > 0) {
    throw new BrokenRelease('Usage: node tools/release/sign.ts <folder> <seed-file>');
  }
  signFolder(folder, seedFile);
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
