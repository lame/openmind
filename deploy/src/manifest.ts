import { BrokenRelease } from './broken.ts';
import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import { isSafePath } from './tar.ts';

/** A file that the release holds. */
export interface ReleaseFile {
  readonly path: string;
  readonly bytes: number;
  readonly sha256: string;
}

/** A setting that a person gives an installation. */
export interface Setting {
  readonly name: string;
  readonly is_secret: boolean;
  readonly description: string;
}

/** What a signed release says about itself and what it holds. */
export interface Manifest {
  readonly format: 1;
  readonly version: string;
  readonly schema_version: number;
  readonly upgrades_from: string;
  readonly is_security: boolean;
  readonly notes: string;
  readonly settings: readonly Setting[];
  readonly worker: Fields;
  readonly files: readonly ReleaseFile[];
}

const MANIFEST_FIELDS: readonly string[] = [
  'format',
  'version',
  'schema_version',
  'upgrades_from',
  'is_security',
  'notes',
  'settings',
  'worker',
  'files',
];
const SETTING_FIELDS: readonly string[] = ['name', 'is_secret', 'description'];
const FILE_FIELDS: readonly string[] = ['path', 'bytes', 'sha256'];
const REQUIRED_FILES: readonly string[] = ['worker/index.js', 'web/index.html'];
const VERSION = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const SHA256 = /^[0-9a-f]{64}$/;

function versionParts(version: string): readonly [bigint, bigint, bigint] {
  const match = VERSION.exec(version);
  if (match === null) {
    throw new BrokenRelease(`"${version}" is not a version. Use three numbers, such as 1.2.3.`);
  }
  const [, major = '0', minor = '0', patch = '0'] = match;
  return [BigInt(major), BigInt(minor), BigInt(patch)];
}

/** Compares two versions by number, so 1.10.0 is after 1.9.0. */
export function compareVersions(a: string, b: string): number {
  const left = versionParts(a);
  const right = versionParts(b);
  if (left[0] !== right[0]) {
    return left[0] > right[0] ? 1 : -1;
  }
  if (left[1] !== right[1]) {
    return left[1] > right[1] ? 1 : -1;
  }
  if (left[2] !== right[2]) {
    return left[2] > right[2] ? 1 : -1;
  }
  return 0;
}

function exact(raw: Fields, keys: readonly string[], what: string): void {
  for (const key of Object.keys(raw)) {
    if (!keys.includes(key)) {
      throw new BrokenRelease(`${what} has an unknown field: ${key}.`);
    }
  }
  for (const key of keys) {
    if (!Object.hasOwn(raw, key)) {
      throw new BrokenRelease(`${what} is missing the ${key} field.`);
    }
  }
}

function text(value: Json | undefined, what: string): string {
  if (typeof value !== 'string') {
    throw new BrokenRelease(`${what} must be text.`);
  }
  return value;
}

function settingOf(value: Json): Setting {
  if (!isFields(value)) {
    throw new BrokenRelease('Each setting must be a JSON object.');
  }
  exact(value, SETTING_FIELDS, 'A setting');
  const name = text(value['name'], 'A setting name');
  if (name === '') {
    throw new BrokenRelease('A setting has no name.');
  }
  const description = text(value['description'], 'A setting description');
  if (description === '') {
    throw new BrokenRelease(`The setting ${name} has no description.`);
  }
  const isSecret = value['is_secret'];
  if (typeof isSecret !== 'boolean') {
    throw new BrokenRelease(`The setting ${name} must say if it is a secret.`);
  }
  return { name, is_secret: isSecret, description };
}

function settingsOf(value: Json | undefined): readonly Setting[] {
  if (!isList(value)) {
    throw new BrokenRelease('The manifest settings must be a list.');
  }
  return value.map(settingOf);
}

function isReleasePath(path: string): boolean {
  return isSafePath(path) && (path.startsWith('worker/') || path.startsWith('web/'));
}

function fileOf(entry: Json): ReleaseFile {
  if (!isFields(entry)) {
    throw new BrokenRelease('Each manifest file must be a JSON object.');
  }
  exact(entry, FILE_FIELDS, 'A manifest file');
  const path = text(entry['path'], 'A file path');
  if (!isReleasePath(path)) {
    throw new BrokenRelease(`The manifest file path is not allowed: ${path}`);
  }
  const bytes = entry['bytes'];
  if (typeof bytes !== 'number' || !Number.isSafeInteger(bytes) || bytes < 0) {
    throw new BrokenRelease(`The manifest gives ${path} a bad size.`);
  }
  const sha256 = text(entry['sha256'], 'A file checksum');
  if (!SHA256.test(sha256)) {
    throw new BrokenRelease(`The manifest gives ${path} a bad SHA-256.`);
  }
  return { path, bytes, sha256 };
}

function filesOf(value: Json | undefined): readonly ReleaseFile[] {
  if (!isList(value)) {
    throw new BrokenRelease('The manifest files must be a list.');
  }
  const files: ReleaseFile[] = [];
  const seen = new Set<string>();
  let previous = '';
  for (const entry of value) {
    const file = fileOf(entry);
    if (file.path < previous) {
      throw new BrokenRelease('The manifest files are not sorted by path.');
    }
    const lower = file.path.toLowerCase();
    if (seen.has(lower)) {
      throw new BrokenRelease(`The manifest lists ${file.path} twice.`);
    }
    seen.add(lower);
    previous = file.path;
    files.push(file);
  }
  const paths = new Set(files.map((file) => file.path));
  for (const required of REQUIRED_FILES) {
    if (!paths.has(required)) {
      throw new BrokenRelease(`The manifest must list ${required}.`);
    }
  }
  return files;
}

function workerOf(value: Json | undefined): Fields {
  if (!isFields(value)) {
    throw new BrokenRelease('The manifest worker settings must be a JSON object.');
  }
  return value;
}

function schemaVersionOf(value: Json | undefined): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value <= 0) {
    throw new BrokenRelease('The manifest schema_version must be a whole number above 0.');
  }
  return value;
}

function manifestOf(raw: Fields): Manifest {
  if (raw['format'] !== 1) {
    throw new BrokenRelease('The manifest format must be 1.');
  }
  const version = text(raw['version'], 'The manifest version');
  compareVersions(version, version);
  const schemaVersion = schemaVersionOf(raw['schema_version']);
  const upgradesFrom = text(raw['upgrades_from'], 'The manifest upgrades_from');
  if (compareVersions(upgradesFrom, version) > 0) {
    throw new BrokenRelease('The manifest upgrades_from is newer than its version.');
  }
  const isSecurity = raw['is_security'];
  if (typeof isSecurity !== 'boolean') {
    throw new BrokenRelease('The manifest is_security must be true or false.');
  }
  const notes = text(raw['notes'], 'The manifest notes');
  if (notes.trim() === '') {
    throw new BrokenRelease('The manifest notes are empty. Say what is new for the owner.');
  }
  const settings = settingsOf(raw['settings']);
  const worker = workerOf(raw['worker']);
  const files = filesOf(raw['files']);
  return {
    format: 1,
    version,
    schema_version: schemaVersion,
    upgrades_from: upgradesFrom,
    is_security: isSecurity,
    notes,
    settings,
    worker,
    files,
  };
}

function utf8Text(bytes: Uint8Array): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    throw new BrokenRelease('The manifest is not valid UTF-8.');
  }
}

/** Reads and checks a manifest from its exact bytes. */
export function readManifest(bytes: Uint8Array): Manifest {
  const parsed = parseJson(utf8Text(bytes));
  if (parsed === undefined) {
    throw new BrokenRelease('The manifest is not valid JSON.');
  }
  if (!isFields(parsed)) {
    throw new BrokenRelease('The manifest is not a JSON object.');
  }
  const format = parsed['format'];
  if (typeof format === 'number' && format !== 1) {
    throw new BrokenRelease('This release needs a newer openmind-host.');
  }
  exact(parsed, MANIFEST_FIELDS, 'The manifest');
  return manifestOf(parsed);
}

/** Writes a manifest as JSON with two spaces and a final newline. */
export function writeManifest(manifest: Manifest): Uint8Array {
  return new TextEncoder().encode(`${JSON.stringify(manifest, null, 2)}\n`);
}
