import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { gzipSync } from 'node:zlib';
import { describe, expect, it } from 'vitest';
import { writeManifest, type Manifest } from './manifest.ts';
import { openRelease, packRelease } from './release.ts';
import { publicKeyOf, sign, type TrustedKey } from './signature.ts';
import { writeTar, type Files } from './tar.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

const sha = (bytes: Uint8Array): string => createHash('sha256').update(bytes).digest('hex');

const SEED = new Uint8Array(32).fill(3);
const OTHER_SEED = new Uint8Array(32).fill(4);
const KEY: TrustedKey = { name: 'test key', public_key: publicKeyOf(SEED) };
const OTHER_KEY: TrustedKey = { name: 'other key', public_key: publicKeyOf(OTHER_SEED) };

const BASE_FILES: Files = new Map([
  ['web/index.html', encode('<html></html>')],
  ['worker/index.js', encode('export default {};')],
]);

const manifestFor = (files: Files): Manifest => {
  const listed = [...files.entries()]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([path, bytes]) => ({ path, bytes: bytes.length, sha256: sha(bytes) }));
  return {
    format: 1,
    version: '1.2.3',
    schema_version: 1,
    upgrades_from: '1.2.3',
    is_security: false,
    notes: 'A small test release.',
    settings: [
      { name: 'ROOT_SECRET', is_secret: true, description: 'Seals backups.' },
      { name: 'SETUP_CODE', is_secret: true, description: 'Opens the first set-up.' },
    ],
    worker: { compatibility_date: '2026-12-01' },
    files: listed,
  };
};

const mustBytes = (files: Files, path: string): Uint8Array => {
  const bytes = files.get(path);
  if (bytes === undefined) {
    throw new Error(`The test file ${path} is missing.`);
  }
  return bytes;
};

const packed = (
  files: Files,
  manifestBytes: Uint8Array,
  seed: Uint8Array = SEED,
  signature?: string,
): Uint8Array => {
  const actual = signature ?? sign(manifestBytes, seed);
  return packRelease({ manifest: manifestBytes, files }, actual);
};

describe('release', () => {
  it('packs and opens a signed release', () => {
    const manifest = manifestFor(BASE_FILES);
    const manifestBytes = writeManifest(manifest);
    const archive = packed(BASE_FILES, manifestBytes);
    const release = openRelease(archive, [KEY]);
    expect(release.manifest).toEqual(manifest);
    expect(release.signed_by).toBe('test key');
    expect(release.files.size).toBe(2);
    expect(release.files.has('manifest.json')).toBe(false);
    expect([...mustBytes(release.files, 'worker/index.js')]).toEqual([
      ...mustBytes(BASE_FILES, 'worker/index.js'),
    ]);
  });

  it('refuses a changed byte in a file', () => {
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const changed = new Map(BASE_FILES);
    const original = mustBytes(BASE_FILES, 'worker/index.js');
    const modified = new Uint8Array(original);
    modified[0] = (modified[0] ?? 0) ^ 1;
    changed.set('worker/index.js', modified);
    expect(() => openRelease(packed(changed, manifestBytes), [KEY])).toThrow('not the file');
    changed.set('worker/index.js', encode('short'));
    expect(() => openRelease(packed(changed, manifestBytes), [KEY])).toThrow('not the size');
  });

  it('refuses a changed byte in the manifest or the signature', () => {
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const signature = sign(manifestBytes, SEED);
    const changedManifest = new Uint8Array(manifestBytes);
    changedManifest[changedManifest.length - 1] = 0x20;
    const badManifest = packRelease({ manifest: changedManifest, files: BASE_FILES }, signature);
    expect(() => openRelease(badManifest, [KEY])).toThrow('No trusted key');
    const changedSignature = `${signature.startsWith('A') ? 'B' : 'A'}${signature.slice(1)}`;
    const badSignature = packRelease(
      { manifest: manifestBytes, files: BASE_FILES },
      changedSignature,
    );
    expect(() => openRelease(badSignature, [KEY])).toThrow('No trusted key');
  });

  it('refuses a file too many or one missing', () => {
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const extra = new Map(BASE_FILES);
    extra.set('web/extra.txt', encode('extra'));
    expect(() => openRelease(packed(extra, manifestBytes), [KEY])).toThrow('does not list');
    const missing = new Map(BASE_FILES);
    missing.delete('web/index.html');
    expect(() => openRelease(packed(missing, manifestBytes), [KEY])).toThrow(
      'missing web/index.html',
    );
  });

  it('refuses a package signed by a key that is not trusted', () => {
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const archive = packed(BASE_FILES, manifestBytes, OTHER_SEED);
    expect(() => openRelease(archive, [KEY])).toThrow('No trusted key');
    expect(openRelease(archive, [KEY, OTHER_KEY]).signed_by).toBe('other key');
  });

  it('refuses bad JSON with a bad signature for its signature, not its JSON', () => {
    const badManifest = encode('{ not json');
    const unsigned = packRelease({ manifest: badManifest, files: BASE_FILES }, 'not-a-signature');
    expect(() => openRelease(unsigned, [KEY])).toThrow('No trusted key');
    const otherSignature = sign(badManifest, OTHER_SEED);
    const other = packRelease({ manifest: badManifest, files: BASE_FILES }, otherSignature);
    expect(() => openRelease(other, [KEY])).toThrow('No trusted key');
  });

  it('refuses a package that is not gzip, or lacks its manifest or signature', () => {
    expect(() => openRelease(encode('not a gzip file'), [KEY])).toThrow('gzip');
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const manifestOnly = gzipSync(writeTar(new Map([['manifest.json', manifestBytes]])));
    expect(() => openRelease(manifestOnly, [KEY])).toThrow('manifest.sig');
    const signatureOnly = gzipSync(writeTar(new Map([['manifest.sig', encode('x')]])));
    expect(() => openRelease(signatureOnly, [KEY])).toThrow('manifest.json');
  });

  it('makes an archive that system tar can list', () => {
    const manifestBytes = writeManifest(manifestFor(BASE_FILES));
    const archive = packed(BASE_FILES, manifestBytes);
    const folder = mkdtempSync(join(tmpdir(), 'openmind-release-'));
    try {
      const path = join(folder, 'openmind-1.2.3.tar.gz');
      writeFileSync(path, archive);
      const listed = spawnSync('tar', ['-tzf', path], { encoding: 'utf8' });
      if (listed.error !== undefined) {
        return;
      }
      expect(listed.status).toBe(0);
      expect(listed.stdout.trim().split('\n')).toEqual([
        'manifest.json',
        'manifest.sig',
        'web/index.html',
        'worker/index.js',
      ]);
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
