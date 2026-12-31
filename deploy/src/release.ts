import { createHash } from 'node:crypto';
import { gunzipSync, gzipSync } from 'node:zlib';
import { BrokenRelease } from './broken.ts';
import { readManifest, type Manifest } from './manifest.ts';
import { signedKey, type TrustedKey } from './signature.ts';
import { readTar, writeTar, type Files } from './tar.ts';

export const MANIFEST = 'manifest.json';
export const SIGNATURE = 'manifest.sig';

/** A release that opened, with what it holds and who signed it. */
export interface Release {
  readonly manifest: Manifest;
  readonly files: Files;
  readonly signed_by: string;
  readonly public_key: string;
  readonly manifest_bytes: Uint8Array;
  readonly signature: string;
}

function sha256Hex(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

function unzip(archive: Uint8Array): Uint8Array {
  try {
    return gunzipSync(archive, { maxOutputLength: 256 * 1024 * 1024 });
  } catch {
    throw new BrokenRelease('The package is not a valid gzip file. Download it again.');
  }
}

function signatureOf(entries: Files): string {
  const bytes = entries.get(SIGNATURE);
  if (bytes === undefined) {
    throw new BrokenRelease('The package has no manifest.sig, so it is not signed.');
  }
  let text: string;
  try {
    text = new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    throw new BrokenRelease('The signature in this package is not valid text.');
  }
  return text.endsWith('\n') ? text.slice(0, -1) : text;
}

function checkFile(path: string, actual: Uint8Array, file: Manifest['files'][number]): void {
  if (actual.length !== file.bytes) {
    throw new BrokenRelease(
      `${path} is not the size its manifest says. Download the package again.`,
    );
  }
  if (sha256Hex(actual) !== file.sha256) {
    throw new BrokenRelease(
      `${path} is not the file its manifest says. Download the package again.`,
    );
  }
}

function listedFiles(entries: Files, manifest: Manifest): Files {
  const listed = new Map(manifest.files.map((file) => [file.path, file]));
  for (const path of entries.keys()) {
    if (path !== MANIFEST && path !== SIGNATURE && !listed.has(path)) {
      throw new BrokenRelease(`The package holds ${path}, which its manifest does not list.`);
    }
  }
  const files = new Map<string, Uint8Array>();
  for (const file of manifest.files) {
    const actual = entries.get(file.path);
    if (actual === undefined) {
      throw new BrokenRelease(`The package is missing ${file.path}.`);
    }
    checkFile(file.path, actual, file);
    files.set(file.path, actual);
  }
  return files;
}

/** Opens a release package and checks its signature and every file before trusting it. */
export function openRelease(archive: Uint8Array, keys: readonly TrustedKey[]): Release {
  const entries = readTar(unzip(archive));
  const manifestBytes = entries.get(MANIFEST);
  if (manifestBytes === undefined) {
    throw new BrokenRelease('The package has no manifest.json, so it is not an Openmind release.');
  }
  const signature = signatureOf(entries);
  const signer = signedKey(manifestBytes, signature, keys);
  if (signer === null) {
    throw new BrokenRelease(
      'No trusted key signed this package. Check where it came from, or give the installer the public key you expect.',
    );
  }
  const manifest = readManifest(manifestBytes);
  const files = listedFiles(entries, manifest);
  return {
    manifest,
    files,
    signed_by: signer.name,
    public_key: signer.public_key,
    manifest_bytes: manifestBytes,
    signature,
  };
}

/** Builds a release package from unsigned parts. */
export function packRelease(
  unsigned: { readonly manifest: Uint8Array; readonly files: Files },
  signature: string,
): Uint8Array {
  const entries = new Map<string, Uint8Array>(unsigned.files);
  entries.set(MANIFEST, unsigned.manifest);
  entries.set(SIGNATURE, new TextEncoder().encode(`${signature}\n`));
  return gzipSync(writeTar(entries), { level: 9 });
}
