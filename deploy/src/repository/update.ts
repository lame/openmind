import { isFields, isList, parseJson, type Fields, type Json } from '../json.ts';
import { compareVersions, readManifest, type Manifest } from '../manifest.ts';
import type { Release } from '../release.ts';
import { repositoryConfig } from '../settings.ts';
import { signedBy } from '../signature.ts';
import { Stopped } from '../stopped.ts';
import type { Files } from '../tar.ts';
import { TRUSTED_KEYS } from '../trusted-keys.ts';
import { parseJsonc } from './jsonc.ts';
import { readReleaseKey } from './key.ts';
import {
  bindingsFor,
  checkUpdateOptions,
  decode,
  encode,
  jsonBytes,
  type UpdateOptions,
} from './options.ts';

const PERSONAL_KEYS: readonly string[] = [
  'name',
  'account_id',
  'routes',
  'route',
  'workers_dev',
  'preview_urls',
  'observability',
];

function currentManifest(files: Files): Manifest {
  const bytes = files.get('openmind/manifest.json');
  if (bytes === undefined) {
    throw new Stopped(
      'This folder is not an Openmind repository: it has no openmind/manifest.json. Nothing was changed.',
    );
  }
  try {
    return readManifest(bytes);
  } catch (error) {
    const why = error instanceof Error ? error.message : 'It cannot be read.';
    throw new Stopped(
      `openmind/manifest.json in this folder cannot be read: ${why} Nothing was changed.`,
    );
  }
}

function checkSigned(files: Files, release: Release): void {
  const keys = [readReleaseKey(files), ...TRUSTED_KEYS];
  if (signedBy(release.manifest_bytes, release.signature, keys) === null) {
    throw new Stopped(
      `Release ${release.manifest.version} was not signed by the key of this repository or by a key Openmind trusts. Nothing was changed.`,
    );
  }
}

function needsUpdate(current: Manifest, next: Manifest): boolean {
  const order = compareVersions(next.version, current.version);
  if (order === 0) {
    return false;
  }
  if (order < 0) {
    throw new Stopped(
      `Release ${next.version} is older than release ${current.version}, which this repository has. Nothing was changed.`,
    );
  }
  if (compareVersions(next.upgrades_from, current.version) > 0) {
    throw new Stopped(
      `Release ${next.version} can only be installed from release ${next.upgrades_from} or newer. Install release ${next.upgrades_from} first, then run this command again.`,
    );
  }
  return true;
}

function currentWrangler(files: Files): Fields {
  const bytes = files.get('wrangler.jsonc');
  if (bytes === undefined) {
    throw new Stopped(
      'This folder has no wrangler.jsonc. Restore it from the repository and try again. Nothing was changed.',
    );
  }
  const parsed = parseJsonc(decode(bytes, 'wrangler.jsonc'));
  if (!isFields(parsed)) {
    throw new Stopped(
      'wrangler.jsonc in this folder cannot be read as JSON with comments. Open it and check for a missing comma or bracket, then try again. Nothing was changed.',
    );
  }
  return parsed;
}

function mergeVars(base: Fields, current: Fields, version: string): Json {
  const currentVars = current['vars'];
  if (currentVars === undefined) {
    return base['vars'] ?? { RELEASE: version };
  }
  if (!isFields(currentVars)) {
    throw new Stopped(
      'wrangler.jsonc has a vars field that is not an object. Nothing was changed.',
    );
  }
  const vars: Record<string, Json> = { RELEASE: version };
  for (const [key, value] of Object.entries(currentVars)) {
    if (key !== 'RELEASE') {
      vars[key] = value;
    }
  }
  return vars;
}

function mergeBucket(entry: Json, currentFiles: Fields): Json {
  if (!isFields(entry) || entry['binding'] !== 'FILES') {
    return entry;
  }
  const merged: Record<string, Json> = { ...entry };
  const bucket = currentFiles['bucket_name'];
  if (typeof bucket === 'string') {
    merged['bucket_name'] = bucket;
  }
  const jurisdiction = currentFiles['jurisdiction'];
  if (typeof jurisdiction === 'string') {
    merged['jurisdiction'] = jurisdiction;
  }
  return merged;
}

function mergeBuckets(base: Fields, current: Fields): Json {
  const releaseBuckets = base['r2_buckets'];
  const currentBuckets = current['r2_buckets'];
  if (currentBuckets === undefined) {
    return releaseBuckets ?? [];
  }
  if (!isList(currentBuckets)) {
    throw new Stopped(
      'wrangler.jsonc has an r2_buckets field that is not a list. Nothing was changed.',
    );
  }
  if (!isList(releaseBuckets)) {
    return releaseBuckets ?? [];
  }
  const currentFiles = currentBuckets.find(
    (entry): entry is Fields => isFields(entry) && entry['binding'] === 'FILES',
  );
  if (currentFiles === undefined) {
    return releaseBuckets;
  }
  return releaseBuckets.map((entry) => mergeBucket(entry, currentFiles));
}

function withNamespaceId(entry: Json, currentRates: readonly Json[]): Json {
  if (!isFields(entry) || typeof entry['name'] !== 'string') {
    return entry;
  }
  const name = entry['name'];
  const match = currentRates.find(
    (other): other is Fields =>
      isFields(other) && other['name'] === name && typeof other['namespace_id'] === 'string',
  );
  if (match === undefined) {
    return entry;
  }
  const namespaceId = match['namespace_id'];
  if (typeof namespaceId !== 'string') {
    return entry;
  }
  return { ...entry, namespace_id: namespaceId };
}

function mergeRates(base: Fields, current: Fields): Json {
  const releaseRates = base['ratelimits'];
  const currentRates = current['ratelimits'];
  if (currentRates === undefined) {
    return releaseRates ?? [];
  }
  if (!isList(currentRates)) {
    throw new Stopped(
      'wrangler.jsonc has a ratelimits field that is not a list. Nothing was changed.',
    );
  }
  if (!isList(releaseRates)) {
    return releaseRates ?? [];
  }
  return releaseRates.map((entry) => withNamespaceId(entry, currentRates));
}

function copyPersonal(base: Record<string, Json>, current: Fields): void {
  for (const key of PERSONAL_KEYS) {
    const value = current[key];
    if (Object.hasOwn(current, key) && value !== undefined) {
      base[key] = value;
    }
  }
  for (const [key, value] of Object.entries(current)) {
    if (!Object.hasOwn(base, key)) {
      base[key] = value;
    }
  }
}

function updatedWrangler(currentFiles: Files, release: Release): Uint8Array {
  const current = currentWrangler(currentFiles);
  const base: Record<string, Json> = {
    ...repositoryConfig(release.manifest, release.manifest.version),
  };
  base['vars'] = mergeVars(base, current, release.manifest.version);
  base['r2_buckets'] = mergeBuckets(base, current);
  base['ratelimits'] = mergeRates(base, current);
  copyPersonal(base, current);
  return jsonBytes(base);
}

function objectField(fields: Fields, key: string): Fields {
  const value = fields[key];
  if (value === undefined) {
    return {};
  }
  if (!isFields(value)) {
    throw new Stopped(
      `package.json has a ${key} field that is not an object. Nothing was changed.`,
    );
  }
  return value;
}

function updatedPackage(currentFiles: Files, options: UpdateOptions): Uint8Array {
  const bytes = currentFiles.get('package.json');
  if (bytes === undefined) {
    throw new Stopped(
      'This folder has no package.json. Restore it from the repository and try again. Nothing was changed.',
    );
  }
  const parsed = parseJson(decode(bytes, 'package.json'));
  if (!isFields(parsed)) {
    throw new Stopped(
      'package.json in this folder cannot be read as JSON. Open it and check for a missing comma or bracket, then try again. Nothing was changed.',
    );
  }
  const result: Record<string, Json> = { ...parsed };
  const deps = objectField(parsed, 'devDependencies');
  result['devDependencies'] = { ...deps, wrangler: options.wrangler };
  const cloudflare = objectField(parsed, 'cloudflare');
  result['cloudflare'] = { ...cloudflare, bindings: bindingsFor(options.keys_page) };
  return jsonBytes(result);
}

function replaceReleaseFiles(files: Map<string, Uint8Array>, release: Release): void {
  for (const path of [...files.keys()]) {
    if (path.startsWith('worker/') || path.startsWith('web/')) {
      files.delete(path);
    }
  }
  for (const [path, bytes] of release.files) {
    if (path.startsWith('worker/') || path.startsWith('web/')) {
      files.set(path, bytes);
    }
  }
}

/** What a copied repository becomes with a newer release, or null when it has that release already. */
export function updatedFiles(
  current: Files,
  release: Release,
  options: UpdateOptions,
): Files | null {
  checkUpdateOptions(options);
  checkSigned(current, release);
  if (!needsUpdate(currentManifest(current), release.manifest)) {
    return null;
  }
  const files = new Map(current);
  replaceReleaseFiles(files, release);
  files.set('openmind/manifest.json', release.manifest_bytes);
  files.set('openmind/manifest.sig', encode(`${release.signature}\n`));
  files.set('wrangler.jsonc', updatedWrangler(current, release));
  files.set('package.json', updatedPackage(current, options));
  return files;
}
