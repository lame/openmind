import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import type { Manifest } from './manifest.ts';
import { NEAR } from './near.ts';
import { Stopped } from './stopped.ts';

/** The name of the plain variable that holds this instance's settings. */
export const HOSTED = 'HOSTED';

/** The release before the one now running, so going back needs nothing else. */
export interface Previous {
  readonly version_id: string;
  readonly release: string;
}

/** The plain variable HOSTED of the Worker: what the installer needs to find it again. */
export interface Hosted {
  readonly address: string;
  readonly domain: string | null;
  readonly bucket: string;
  readonly previous: Previous | null;
}

const HOSTED_FIELDS: readonly string[] = ['address', 'domain', 'bucket', 'previous'];
const PREVIOUS_FIELDS: readonly string[] = ['version_id', 'release'];

function exact(raw: Fields, keys: readonly string[], what: string): void {
  for (const key of Object.keys(raw)) {
    if (!keys.includes(key)) {
      throw new Stopped(`${what} has an unknown field: ${key}.`);
    }
  }
  for (const key of keys) {
    if (!Object.hasOwn(raw, key)) {
      throw new Stopped(`${what} is missing the ${key} field.`);
    }
  }
}

function previousOf(value: Json): Previous | null {
  if (value === null) {
    return null;
  }
  if (!isFields(value)) {
    throw new Stopped('The HOSTED setting has a previous value that is not an object.');
  }
  exact(value, PREVIOUS_FIELDS, 'The HOSTED previous value');
  const versionId = value['version_id'];
  const release = value['release'];
  if (typeof versionId !== 'string' || versionId === '') {
    throw new Stopped('The HOSTED setting has no previous version id.');
  }
  if (typeof release !== 'string' || release === '') {
    throw new Stopped('The HOSTED setting has no previous release.');
  }
  return { version_id: versionId, release };
}

/** Reads HOSTED strictly, so a value this tool does not know is never guessed at. */
export function readHosted(text: string): Hosted {
  const parsed = parseJson(text);
  if (!isFields(parsed)) {
    throw new Stopped('The HOSTED setting is not valid JSON.');
  }
  exact(parsed, HOSTED_FIELDS, 'The HOSTED setting');
  const address = parsed['address'];
  const domain = parsed['domain'];
  const bucket = parsed['bucket'];
  if (typeof address !== 'string') {
    throw new Stopped('The HOSTED setting must have an address as text.');
  }
  if (domain !== null && typeof domain !== 'string') {
    throw new Stopped('The HOSTED setting must have a domain as text or null.');
  }
  if (typeof bucket !== 'string' || bucket === '') {
    throw new Stopped('The HOSTED setting must have a bucket name.');
  }
  const previous = parsed['previous'];
  if (previous === undefined) {
    throw new Stopped('The HOSTED setting is missing the previous field.');
  }
  return { address, domain, bucket, previous: previousOf(previous) };
}

function assetsFor(worker: Fields): Fields {
  const assets = worker['assets'];
  if (isFields(assets)) {
    return { ...assets, directory: 'web' };
  }
  return { directory: 'web' };
}

function bucketEntry(entry: Json, bucket: string): Json {
  if (!isFields(entry) || entry['binding'] !== 'FILES') {
    return entry;
  }
  return { ...entry, bucket_name: bucket };
}

function bucketsFor(worker: Fields, bucket: string): readonly Json[] {
  const raw = worker['r2_buckets'];
  if (!isList(raw)) {
    return [{ binding: 'FILES', bucket_name: bucket }];
  }
  return raw.map((entry) => bucketEntry(entry, bucket));
}

function baseConfig(
  manifest: Manifest,
  options: { readonly name: string; readonly bucket: string },
): Record<string, Json> {
  const worker = manifest.worker;
  return {
    ...worker,
    name: options.name,
    main: 'worker/index.js',
    no_bundle: true,
    find_additional_modules: true,
    rules: [{ type: 'CompiledWasm', globs: ['**/*.wasm'] }],
    assets: assetsFor(worker),
    r2_buckets: bucketsFor(worker, options.bucket),
    keep_vars: true,
    preview_urls: false,
  };
}

/** The wrangler.json of one release in one installation. */
export function configFor(
  manifest: Manifest,
  options: {
    readonly name: string;
    readonly hosted: Hosted;
    readonly release: string;
    /** Only for a new instance. Later ones keep the variable that is there. */
    readonly near?: string | undefined;
  },
): Fields {
  const config = baseConfig(manifest, { name: options.name, bucket: options.hosted.bucket });
  config['vars'] = {
    RELEASE: options.release,
    [HOSTED]: JSON.stringify(options.hosted),
    ...(options.near === undefined ? {} : { [NEAR]: options.near }),
  };
  if (options.hosted.domain === null) {
    config['workers_dev'] = true;
  } else {
    config['workers_dev'] = false;
    config['routes'] = [{ pattern: options.hosted.domain, custom_domain: true }];
  }
  return config;
}

/** The wrangler configuration of a small public repository before anyone copies it. */
export function repositoryConfig(manifest: Manifest, release: string): Fields {
  const config = baseConfig(manifest, { name: 'openmind', bucket: 'openmind-files' });
  config['workers_dev'] = true;
  // Cloudflare asks for it when somebody presses the button, because it is listed here.
  config['vars'] = { RELEASE: release, [NEAR]: '' };
  return config;
}

/** The address of an instance with its scheme, without a trailing slash. */
export function httpBase(address: string): string {
  const trimmed = address.trim().replace(/\/+$/u, '');
  if (/^https?:\/\//iu.test(trimmed)) {
    return trimmed;
  }
  return `https://${trimmed}`;
}

/** The page on which the owner finishes the first set-up. */
export function setUpAddress(address: string): string {
  return `${httpBase(address)}/set-up`;
}
