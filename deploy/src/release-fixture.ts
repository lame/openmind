import { createHash } from 'node:crypto';
import type { Fields } from './json.ts';
import { writeManifest, type Manifest, type ReleaseFile } from './manifest.ts';
import { packRelease } from './release.ts';
import { publicKeyOf, sign } from './signature.ts';
import type { Files } from './tar.ts';

export const GOOD_SEED = new Uint8Array(32).fill(7);
export const OTHER_SEED = new Uint8Array(32).fill(8);

export interface MakeReleaseOptions {
  readonly version: string;
  readonly schema_version?: number;
  readonly upgrades_from?: string;
  readonly is_security?: boolean;
  readonly seed?: Uint8Array;
  /** The last change to the classes that hold the data. */
  readonly migration_tag?: string;
  readonly notes?: string;
  readonly worker?: Fields;
  readonly files?: Files;
}

export interface BuiltRelease {
  readonly manifest: Manifest;
  readonly archive: Uint8Array;
  readonly public_key: string;
  readonly seed: Uint8Array;
}

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

function sha256Hex(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

function defaultFiles(): Files {
  return new Map([
    ['web/index.html', encode('<html><body>Openmind</body></html>')],
    ['worker/engine.wasm', new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00])],
    ['worker/index.js', encode('export default { fetch() { return new Response("ok"); } };')],
  ]);
}

function defaultWorker(options: MakeReleaseOptions): Fields {
  return {
    compatibility_date: '2026-12-01',
    assets: { binding: 'ASSETS', run_worker_first: ['/api/*'] },
    durable_objects: { bindings: [{ name: 'COMPANY_STORE', class_name: 'CompanyStore' }] },
    migrations: [{ tag: options.migration_tag ?? 'v1', new_sqlite_classes: ['CompanyStore'] }],
    r2_buckets: [{ binding: 'FILES' }],
    send_email: [{ name: 'EMAIL' }],
  };
}

function listed(files: Files): readonly ReleaseFile[] {
  return [...files.entries()]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([path, bytes]) => ({ path, bytes: bytes.length, sha256: sha256Hex(bytes) }));
}

/** Builds a signed release package with made-up files, for tests. */
export function makeRelease(options: MakeReleaseOptions): BuiltRelease {
  const seed = options.seed ?? GOOD_SEED;
  const files = options.files ?? defaultFiles();
  const manifest: Manifest = {
    format: 1,
    version: options.version,
    schema_version: options.schema_version ?? 1,
    upgrades_from: options.upgrades_from ?? options.version,
    is_security: options.is_security ?? false,
    notes: options.notes ?? 'A made-up release for tests.',
    settings: [
      { name: 'ROOT_SECRET', is_secret: true, description: 'Seals backups.' },
      { name: 'SETUP_CODE', is_secret: true, description: 'Opens the first set-up.' },
    ],
    worker: options.worker ?? defaultWorker(options),
    files: listed(files),
  };
  const manifestBytes = writeManifest(manifest);
  const archive = packRelease({ manifest: manifestBytes, files }, sign(manifestBytes, seed));
  return { manifest, archive, public_key: publicKeyOf(seed), seed };
}
