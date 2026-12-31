import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { BrokenRelease } from './broken.ts';
import { isFields, parseJson, type Fields, type Json } from './json.ts';
import {
  compareVersions,
  readManifest,
  writeManifest,
  type Manifest,
  type ReleaseFile,
} from './manifest.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

const releaseFile = (path: string, body: string): ReleaseFile => ({
  path,
  bytes: encode(body).length,
  sha256: createHash('sha256').update(body).digest('hex'),
});

const base = (): Manifest => ({
  format: 1,
  version: '1.2.3',
  schema_version: 4,
  upgrades_from: '1.1.0',
  is_security: false,
  notes: 'Adds a small thing for the owner.',
  settings: [
    { name: 'ROOT_SECRET', is_secret: true, description: 'Seals backups.' },
    { name: 'SETUP_CODE', is_secret: true, description: 'Opens the first set-up.' },
  ],
  worker: { compatibility_date: '2026-12-01' },
  files: [releaseFile('web/index.html', 'web'), releaseFile('worker/index.js', 'worker')],
});

const withFiles = (files: readonly ReleaseFile[]): Manifest => ({ ...base(), files });

const edited = (manifest: Manifest, change: (raw: Record<string, Json>) => void): string => {
  const parsed = parseJson(new TextDecoder().decode(writeManifest(manifest)));
  if (!isFields(parsed)) {
    throw new Error('The test manifest is not an object.');
  }
  const raw: Record<string, Json> = { ...parsed };
  change(raw);
  return JSON.stringify(raw);
};

const fields = (manifest: Manifest): Fields => {
  const parsed = parseJson(new TextDecoder().decode(writeManifest(manifest)));
  if (!isFields(parsed)) {
    throw new Error('The test manifest is not an object.');
  }
  return parsed;
};

describe('manifest', () => {
  it('writes and reads back with two spaces and a final newline', () => {
    const manifest = base();
    const bytes = writeManifest(manifest);
    const text = new TextDecoder().decode(bytes);
    expect(text.endsWith('\n')).toBe(true);
    expect(text).toContain('\n  "format": 1');
    expect(readManifest(bytes)).toEqual(manifest);
  });

  it('asks for a newer host when the format is not 1', () => {
    const text = edited(base(), (raw) => {
      raw['format'] = 2;
    });
    expect(() => readManifest(encode(text))).toThrow('This release needs a newer openmind-host.');
  });

  it('refuses an unknown field, a missing field and text that is no manifest', () => {
    const extra = edited(base(), (raw) => {
      raw['extra'] = true;
    });
    expect(() => readManifest(encode(extra))).toThrow('unknown field: extra');
    const missing = edited(base(), (raw) => {
      delete raw['notes'];
    });
    expect(() => readManifest(encode(missing))).toThrow('missing');
    expect(() => readManifest(new Uint8Array([0x7b, 0xff, 0x7d]))).toThrow('UTF-8');
    expect(() => readManifest(encode('{'))).toThrow('JSON');
    expect(() => readManifest(encode('[]'))).toThrow('object');
  });

  it('compares versions by number and refuses text that is no version', () => {
    expect(compareVersions('1.10.0', '1.9.0')).toBe(1);
    expect(compareVersions('1.9.0', '1.10.0')).toBe(-1);
    expect(compareVersions('2.0.0', '2.0.0')).toBe(0);
    for (const bad of ['1.2', '01.2.3', '1.2.3-beta', '1.2.3.4', '', 'v1.2.3']) {
      expect(() => compareVersions(bad, '1.2.3'), bad).toThrow(BrokenRelease);
    }
    expect(fields(base())['version']).toBe('1.2.3');
  });

  it('refuses a version, upgrades_from, schema_version or notes that is wrong', () => {
    expect(() => readManifest(encode(edited(base(), (raw) => (raw['version'] = '1.2'))))).toThrow(
      BrokenRelease,
    );
    const newerUpgrade = edited(base(), (raw) => {
      raw['upgrades_from'] = '1.2.4';
    });
    expect(() => readManifest(encode(newerUpgrade))).toThrow('upgrades_from');
    const zeroSteps = edited(base(), (raw) => {
      raw['schema_version'] = 0;
    });
    expect(() => readManifest(encode(zeroSteps))).toThrow('schema_version');
    const noNotes = edited(base(), (raw) => {
      raw['notes'] = '   ';
    });
    expect(() => readManifest(encode(noNotes))).toThrow('notes');
    const notSecurity = edited(base(), (raw) => {
      raw['is_security'] = 'yes';
    });
    expect(() => readManifest(encode(notSecurity))).toThrow('is_security');
  });

  it('checks every file path, size, checksum and order', () => {
    const outside = { ...base(), files: [releaseFile('other/index.html', 'x')] };
    expect(() => readManifest(writeManifest(outside))).toThrow('not allowed');
    const parent = withFiles([
      { ...releaseFile('worker/index.js', 'worker'), path: '../worker/index.js' },
      releaseFile('web/index.html', 'web'),
    ]);
    expect(() => readManifest(writeManifest(parent))).toThrow('not allowed');
    const badHash: ReleaseFile = {
      path: 'web/index.html',
      bytes: 3,
      sha256: 'A'.repeat(64),
    };
    expect(() =>
      readManifest(writeManifest(withFiles([badHash, releaseFile('worker/index.js', 'worker')]))),
    ).toThrow('SHA-256');
    const unsorted = withFiles([
      releaseFile('worker/index.js', 'worker'),
      releaseFile('web/index.html', 'web'),
    ]);
    expect(() => readManifest(writeManifest(unsorted))).toThrow('sorted');
    const twice = withFiles([
      releaseFile('web/INDEX.HTML', 'one'),
      releaseFile('web/index.html', 'two'),
      releaseFile('worker/index.js', 'worker'),
    ]);
    expect(() => readManifest(writeManifest(twice))).toThrow('twice');
    const missing = withFiles([releaseFile('worker/index.js', 'worker')]);
    expect(() => readManifest(writeManifest(missing))).toThrow('web/index.html');
  });

  it('checks settings and worker settings', () => {
    const badSetting = edited(base(), (raw) => {
      raw['settings'] = [{ name: 'ROOT_SECRET', is_secret: true, description: '' }];
    });
    expect(() => readManifest(encode(badSetting))).toThrow('description');
    const unknownSetting = edited(base(), (raw) => {
      raw['settings'] = [{ name: 'ROOT_SECRET', is_secret: true, description: 'x', extra: 1 }];
    });
    expect(() => readManifest(encode(unknownSetting))).toThrow('unknown field: extra');
    const badWorker = edited(base(), (raw) => {
      raw['worker'] = [];
    });
    expect(() => readManifest(encode(badWorker))).toThrow('worker');
  });
});
