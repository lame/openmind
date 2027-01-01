import { createHash } from 'node:crypto';
import { resolve, sep } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, isList, type Fields, type Json } from '../../deploy/src/json.ts';
import type { Setting } from '../../deploy/src/manifest.ts';
import { isPublicKey, type TrustedKey } from '../../deploy/src/signature.ts';

const REMOVED = new Set([
  '$schema',
  'name',
  'main',
  'workers_dev',
  'preview_urls',
  'previews',
  'build',
]);
const KEPT = [
  'compatibility_date',
  'limits',
  'observability',
  'assets',
  'durable_objects',
  'migrations',
  'r2_buckets',
  'send_email',
  'ratelimits',
];
const KNOWN = new Set([...REMOVED, ...KEPT]);

function without(value: Json, removed: string, what: string): Fields {
  if (!isFields(value)) {
    throw new BrokenRelease(`${what} in wrangler.jsonc must be an object.`);
  }
  const result: Record<string, Json> = {};
  for (const [key, item] of Object.entries(value)) {
    if (key !== removed) {
      result[key] = item;
    }
  }
  return result;
}

function r2Buckets(value: Json): readonly Json[] {
  if (!isList(value)) {
    throw new BrokenRelease('r2_buckets in wrangler.jsonc must be a list.');
  }
  return value.map((entry) => without(entry, 'bucket_name', 'Each r2_buckets entry'));
}

/** The Worker settings that every instance shares, from the parsed wrangler.jsonc. */
export function workerSettings(raw: Fields): Fields {
  const settings: Record<string, Json> = {};
  for (const [key, value] of Object.entries(raw)) {
    if (!KNOWN.has(key)) {
      throw new BrokenRelease(
        `Unknown field ${key} in wrangler.jsonc. Decide whether each instance sets it.`,
      );
    }
    if (REMOVED.has(key)) {
      continue;
    }
    if (key === 'assets') {
      settings[key] = without(value, 'directory', 'assets');
    } else if (key === 'r2_buckets') {
      settings[key] = r2Buckets(value);
    } else {
      settings[key] = value;
    }
  }
  return settings;
}

const INCLUDE = 'include_str!("../migrations/';

/** How many database steps a release has seen. */
export function schemaVersion(files: readonly string[], migrationsRs: string): number {
  const sql = files.filter((name) => name.endsWith('.sql')).length;
  const included = migrationsRs.split(INCLUDE).length - 1;
  if (included !== sql) {
    throw new BrokenRelease(
      `migrations.rs includes ${included} steps, but there are ${sql} .sql files.`,
    );
  }
  return sql;
}

/** What a person must give an installation, besides what the app sets itself. */
export const SETTINGS: readonly Setting[] = [
  {
    name: 'ROOT_SECRET',
    is_secret: true,
    description: 'Seals backups and everything private. Without it no backup opens.',
  },
  {
    name: 'SETUP_CODE',
    is_secret: true,
    description: 'Opens the first set-up, once.',
  },
];

/** True when a path is the folder or below it. */
export function isInsideRepository(folder: string, path: string): boolean {
  const root = resolve(folder);
  const full = resolve(path);
  return full === root || full.startsWith(`${root}${sep}`);
}

/** The lowercase SHA-256 of some bytes. */
export function sha256Hex(bytes: Uint8Array): string {
  return createHash('sha256').update(bytes).digest('hex');
}

/** A package to publish needs a key installers trust, and each one must be a whole public key. */
export function refuseUnusableKeys(keys: readonly TrustedKey[]): void {
  if (keys.length === 0) {
    throw new BrokenRelease(
      'deploy/src/trusted-keys.ts names no key, so an installer would trust no release. Put the public half of the release key into it first, or run with --trial.',
    );
  }
  for (const key of keys) {
    if (!isPublicKey(key.public_key)) {
      throw new BrokenRelease(
        `The trusted key ${key.name} in deploy/src/trusted-keys.ts is not a whole public key. Put the public half of the release key there.`,
      );
    }
  }
}

/** A trial is signed with a throwaway key, which no installer needs to trust. */
export function checkSigningKey(
  trusted: readonly TrustedKey[],
  publicKey: string,
  trial: boolean,
): void {
  if (!trial) {
    refuseUnknownKey(trusted, publicKey);
  }
}

/** An installer refuses a release that a key it doesn't know has signed. Until it names one, any does. */
export function refuseUnknownKey(trusted: readonly TrustedKey[], publicKey: string): void {
  if (trusted.length > 0 && !trusted.some((key) => key.public_key === publicKey)) {
    throw new BrokenRelease(
      `No installer trusts this key, whose public half is ${publicKey}. Use the one that deploy/src/trusted-keys.ts names.`,
    );
  }
}

/**
 * A build leaves the program of the one before in its folder, under another name. It would go into the
 * release too, twice as large, and with code that nobody meant to ship.
 */
export function leftovers(worker: ReadonlyMap<string, Uint8Array>): readonly string[] {
  const decoder = new TextDecoder();
  const scripts = [...worker]
    .filter(([path]) => path.endsWith('.js'))
    .map(([, bytes]) => decoder.decode(bytes));
  return [...worker.keys()].filter((path) => {
    const name = path.slice(path.lastIndexOf('/') + 1);
    return name.endsWith('.wasm') && !scripts.some((script) => script.includes(name));
  });
}
