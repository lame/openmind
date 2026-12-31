import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, parseJson } from '../../deploy/src/json.ts';
import { openRelease } from '../../deploy/src/release.ts';
import { repositoryFiles } from '../../deploy/src/repository.ts';
import type { TrustedKey } from '../../deploy/src/signature.ts';
import { Stopped } from '../../deploy/src/stopped.ts';
import type { Files } from '../../deploy/src/tar.ts';

interface ButtonArgs {
  readonly release: string;
  readonly folder: string;
  readonly trust: string;
  readonly repository: string;
  readonly keysPage: string;
}

function valueAfter(args: readonly string[], index: number, flag: string): string {
  const value = args[index + 1];
  if (value === undefined || value.startsWith('--')) {
    throw new BrokenRelease(`${flag} needs a value after it.`);
  }
  return value;
}

interface Flags {
  trust: string | undefined;
  repository: string | undefined;
  keysPage: string | undefined;
}

function takeFlag(args: readonly string[], index: number, flags: Flags): number | null {
  const arg = args[index] ?? '';
  if (arg === '--trust') {
    flags.trust = valueAfter(args, index, arg);
    return index + 1;
  }
  if (arg === '--repository') {
    flags.repository = valueAfter(args, index, arg);
    return index + 1;
  }
  if (arg === '--keys-page') {
    flags.keysPage = valueAfter(args, index, arg);
    return index + 1;
  }
  if (arg.startsWith('-')) {
    throw new BrokenRelease(`Unknown option: ${arg}`);
  }
  return null;
}

function parseArgs(args: readonly string[]): ButtonArgs {
  const positional: string[] = [];
  const flags: Flags = { trust: undefined, repository: undefined, keysPage: undefined };
  for (let index = 0; index < args.length; index += 1) {
    const next = takeFlag(args, index, flags);
    if (next !== null) {
      index = next;
    } else {
      positional.push(args[index] ?? '');
    }
  }
  const [release, folder] = positional;
  if (
    release === undefined ||
    folder === undefined ||
    positional.length > 2 ||
    flags.trust === undefined ||
    flags.repository === undefined ||
    flags.keysPage === undefined
  ) {
    throw new BrokenRelease(
      'Usage: node tools/release/button.ts <release.tar.gz> <new empty folder> --trust <public key file> --repository <https://...> --keys-page <https://...>',
    );
  }
  return {
    release,
    folder,
    trust: flags.trust,
    repository: flags.repository,
    keysPage: flags.keysPage,
  };
}

function readKey(path: string): TrustedKey {
  if (!existsSync(path)) {
    throw new BrokenRelease(`The trust file ${path} does not exist.`);
  }
  const text = readFileSync(path, 'utf8').trim();
  if (text === '') {
    throw new BrokenRelease(`The trust file ${path} is empty. Give a file with a public key.`);
  }
  const parsed = parseJson(text);
  if (isFields(parsed) && typeof parsed['public_key'] === 'string') {
    const name = typeof parsed['name'] === 'string' ? parsed['name'] : 'the key you gave';
    return { name, public_key: parsed['public_key'] };
  }
  return { name: 'the key you gave', public_key: text };
}

function wranglerPinned(root: string): string {
  const path = join(root, 'deploy/package.json');
  const parsed = parseJson(readFileSync(path, 'utf8'));
  if (!isFields(parsed)) {
    throw new BrokenRelease('Could not read deploy/package.json.');
  }
  const dependencies = parsed['dependencies'];
  if (!isFields(dependencies) || typeof dependencies['wrangler'] !== 'string') {
    throw new BrokenRelease('deploy/package.json does not pin wrangler.');
  }
  return dependencies['wrangler'];
}

function prepareFolder(folderArg: string): string {
  const folder = resolve(folderArg);
  if (existsSync(folder)) {
    const stat = statSync(folder);
    if (!stat.isDirectory()) {
      throw new BrokenRelease(`The path ${folderArg} is not a folder.`);
    }
    if (readdirSync(folder).length > 0) {
      throw new BrokenRelease(`The folder ${folderArg} is not empty. Choose a new empty folder.`);
    }
  }
  return folder;
}

function pageFor(repository: string): Uint8Array {
  const pagePath = resolve(import.meta.dirname, '../../deploy/page/keys.html');
  const text = readFileSync(pagePath, 'utf8');
  const marker = '<meta name="openmind-repository" content="">';
  if (!text.includes(marker)) {
    throw new BrokenRelease('deploy/page/keys.html has no openmind-repository meta tag.');
  }
  const escaped = repository
    .replaceAll('&', '&amp;')
    .replaceAll('"', '&quot;')
    .replaceAll('<', '&lt;')
    .replaceAll('>', '&gt;');
  const filled = `<meta name="openmind-repository" content="${escaped}">`;
  return new TextEncoder().encode(text.replace(marker, filled));
}

function writeTree(folder: string, files: Files): void {
  for (const [path, bytes] of files) {
    const to = join(folder, path);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, bytes);
  }
}

function makeRepository(args: readonly string[]): void {
  const options = parseArgs(args);
  const root = resolve(import.meta.dirname, '../..');
  const releasePath = resolve(options.release);
  if (!existsSync(releasePath)) {
    throw new BrokenRelease(`The release file ${options.release} does not exist.`);
  }
  const release = openRelease(new Uint8Array(readFileSync(releasePath)), [readKey(options.trust)]);
  const files = new Map(
    repositoryFiles(release, {
      repository: options.repository,
      keys_page: options.keysPage,
      wrangler: wranglerPinned(root),
    }),
  );
  files.set('keys.html', pageFor(options.repository));
  const folder = prepareFolder(options.folder);
  mkdirSync(folder, { recursive: true });
  writeTree(folder, files);
  const shown = relative(process.cwd(), folder);
  console.log(`${shown === '' ? folder : shown}: ${files.size} files, including keys.html`);
}

try {
  makeRepository(process.argv.slice(2));
} catch (error) {
  console.error(error instanceof BrokenRelease || error instanceof Stopped ? error.message : error);
  process.exitCode = 1;
}
