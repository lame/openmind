import { isFields, isList, parseJson } from './json.ts';
import { openRelease, type Release } from './release.ts';
import { BrokenRelease } from './broken.ts';
import type { TrustedKey } from './signature.ts';
import { Stopped } from './stopped.ts';
import { TRUSTED_KEYS } from './trusted-keys.ts';
import type { World } from './world.ts';

const RELEASES = 'https://api.github.com/repos/lame/openmind/releases';
const LATEST_RELEASE = `${RELEASES}/latest`;

/** Which package to use: a file, or else the latest release from GitHub. */
export interface ReleaseChoice {
  readonly release: string | undefined;
  readonly trust: readonly string[];
  /** Keys a repository brought with it, so it can check its own releases. */
  readonly keys?: readonly TrustedKey[];
}

interface Asset {
  readonly version: string;
  readonly url: string;
}

/** What the newest release on GitHub is. */
export interface LatestRelease {
  readonly version: string;
  readonly is_security: boolean | null;
}

function decodeText(bytes: Uint8Array, path: string): string {
  try {
    return new TextDecoder('utf-8', { fatal: true }).decode(bytes);
  } catch {
    throw new Stopped(`The key file ${path} is not valid text. Give a file with a public key.`);
  }
}

function keyOfFile(world: World, path: string): TrustedKey {
  const bytes = world.read(path);
  if (bytes === null) {
    throw new Stopped(`The key file ${path} does not exist. Check the path after --trust.`);
  }
  const text = decodeText(bytes, path).trim();
  if (text === '') {
    throw new Stopped(`The key file ${path} is empty. Give a file with a public key.`);
  }
  const parsed = parseJson(text);
  if (isFields(parsed) && typeof parsed['public_key'] === 'string') {
    const name = typeof parsed['name'] === 'string' ? parsed['name'] : 'the key you gave';
    return { name, public_key: parsed['public_key'] };
  }
  return { name: 'the key you gave', public_key: text };
}

/** The trusted keys of this tool, plus any that a person named with --trust. */
export function trustedKeys(
  world: World,
  paths: readonly string[],
  keys: readonly TrustedKey[] = [],
): readonly TrustedKey[] {
  return [...TRUSTED_KEYS, ...keys, ...paths.map((path) => keyOfFile(world, path))];
}

function assetOf(version: string, assets: readonly unknown[]): Asset | null {
  const wanted = `openmind-${version}.tar.gz`;
  for (const item of assets) {
    if (!isFields(item) || item['name'] !== wanted) {
      continue;
    }
    const url = item['browser_download_url'];
    if (typeof url === 'string') {
      return { version, url };
    }
    const fallback = item['url'];
    if (typeof fallback === 'string') {
      return { version, url: fallback };
    }
  }
  return null;
}

function assetInBody(body: string): Asset | null {
  const parsed = parseJson(body);
  if (!isFields(parsed) || typeof parsed['tag_name'] !== 'string') {
    return null;
  }
  const tag = parsed['tag_name'];
  const version = tag.startsWith('v') ? tag.slice(1) : tag;
  const assets = parsed['assets'];
  if (!isList(assets)) {
    return null;
  }
  return assetOf(version, assets);
}

async function assetAt(world: World, address: string): Promise<Asset | null> {
  const answer = await world.ask(address, { method: 'GET' });
  if (answer?.status !== 200) {
    return null;
  }
  return assetInBody(answer.body);
}

async function downloadAsset(world: World, asset: Asset): Promise<Uint8Array> {
  const bytes = await world.download(asset.url);
  if (bytes === null) {
    throw new Stopped(
      'Could not download the release from GitHub. Try again, or give a release file with --release <file>.',
    );
  }
  return bytes;
}

/** Opens a release that is a file on this computer. */
export function releaseFile(
  world: World,
  path: string,
  trust: readonly string[],
  keys: readonly TrustedKey[] = [],
): Release {
  const allowed = trustedKeys(world, trust, keys);
  const bytes = world.read(path);
  if (bytes === null) {
    throw new Stopped(`The release file ${path} does not exist. Check the path after --release.`);
  }
  return openRelease(bytes, allowed);
}

/** Opens exactly this release from GitHub, to install again what runs already. */
export async function loadVersion(
  world: World,
  version: string,
  trust: readonly string[],
): Promise<Release> {
  const keys = trustedKeys(world, trust);
  const asset = await assetAt(world, `${RELEASES}/tags/v${version}`);
  if (asset?.version !== version) {
    throw new Stopped(
      `Release ${version} runs here and has to be installed again, but GitHub did not give it. Give its file with --release <file>.`,
    );
  }
  const release = openRelease(await downloadAsset(world, asset), keys);
  if (release.manifest.version !== version) {
    throw new Stopped(
      `GitHub gave release ${release.manifest.version} under the name of release ${version}, so nothing was installed.`,
    );
  }
  return release;
}

/** Opens the release named by --release, or else the newest release from GitHub. */
export async function loadRelease(world: World, choice: ReleaseChoice): Promise<Release> {
  if (choice.release !== undefined) {
    return releaseFile(world, choice.release, choice.trust, choice.keys ?? []);
  }
  const keys = trustedKeys(world, choice.trust, choice.keys);
  const asset = await assetAt(world, LATEST_RELEASE);
  if (asset === null) {
    throw new Stopped(
      'Could not ask GitHub for the newest release. Check your connection, or give a release file with --release <file>.',
    );
  }
  return openRelease(await downloadAsset(world, asset), keys);
}

function openedRelease(bytes: Uint8Array, keys: readonly TrustedKey[]): Release | null {
  try {
    return openRelease(bytes, keys);
  } catch (error) {
    if (error instanceof BrokenRelease) {
      return null;
    }
    throw error;
  }
}

/** The version and security mark of the newest release, or null when GitHub did not answer. */
export async function newestRelease(
  world: World,
  trust: readonly string[],
): Promise<LatestRelease | null> {
  const asset = await assetAt(world, LATEST_RELEASE);
  if (asset === null) {
    return null;
  }
  const bytes = await world.download(asset.url);
  if (bytes === null) {
    return { version: asset.version, is_security: null };
  }
  const keys = trustedKeys(world, trust);
  const release = openedRelease(bytes, keys);
  if (release === null) {
    return { version: asset.version, is_security: null };
  }
  return { version: release.manifest.version, is_security: release.manifest.is_security };
}
