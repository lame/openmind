import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { experimental_readRawConfig } from 'wrangler';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, parseJson, type Fields } from '../../deploy/src/json.ts';
import {
  readManifest,
  writeManifest,
  type Manifest,
  type ReleaseFile,
} from '../../deploy/src/manifest.ts';
import { MANIFEST } from '../../deploy/src/release.ts';
import type { Files } from '../../deploy/src/tar.ts';
import { notWrittenDown } from '../gates/steps.ts';
import { DATABASES, stepsIn } from '../upgrades/steps.ts';
import { leftovers, SETTINGS, schemaVersion, sha256Hex, workerSettings } from './parts.ts';

interface PackArgs {
  readonly version: string;
  readonly notesFile: string;
  readonly security: boolean;
  readonly upgradesFrom: string;
}

interface ManifestInput {
  readonly version: string;
  readonly notes: string;
  readonly schema: number;
  readonly upgradesFrom: string;
  readonly isSecurity: boolean;
  readonly worker: Fields;
}

function valueAfter(args: readonly string[], index: number, flag: string): string {
  const value = args[index + 1];
  if (value === undefined) {
    throw new BrokenRelease(`${flag} needs a version after it.`);
  }
  return value;
}

function finishArgs(
  positional: readonly string[],
  security: boolean,
  upgradesFrom: string | undefined,
): PackArgs {
  const [version, notesFile] = positional;
  if (version === undefined || notesFile === undefined || positional.length > 2) {
    throw new BrokenRelease(
      'Usage: node tools/release/pack.ts <version> <notes-file> [--security] [--upgrades-from <version>]',
    );
  }
  return { version, notesFile, security, upgradesFrom: upgradesFrom ?? version };
}

function parseArgs(args: readonly string[]): PackArgs {
  const positional: string[] = [];
  let security = false;
  let upgradesFrom: string | undefined;
  for (let index = 0; index < args.length; index += 1) {
    const arg = args[index] ?? '';
    if (arg === '--security') {
      security = true;
    } else if (arg === '--upgrades-from') {
      upgradesFrom = valueAfter(args, index, arg);
      index += 1;
    } else if (arg.startsWith('-')) {
      throw new BrokenRelease(`Unknown option: ${arg}`);
    } else {
      positional.push(arg);
    }
  }
  return finishArgs(positional, security, upgradesFrom);
}

function workerSettingsFromConfig(root: string): Fields {
  const config = join(root, 'crates/api/wrangler.jsonc');
  const { rawConfig } = experimental_readRawConfig({ config });
  const parsed = parseJson(JSON.stringify(rawConfig));
  if (!isFields(parsed)) {
    throw new BrokenRelease('Could not read crates/api/wrangler.jsonc.');
  }
  return workerSettings(parsed);
}

function readWorker(root: string): Map<string, Uint8Array> {
  const folder = join(root, 'target/release-worker');
  if (!existsSync(folder)) {
    throw new BrokenRelease('target/release-worker is missing. Run npm run release:build first.');
  }
  const files = new Map<string, Uint8Array>();
  for (const entry of readdirSync(folder, { withFileTypes: true })) {
    if (!entry.isFile() || !/\.(?:js|wasm)$/u.test(entry.name)) {
      continue;
    }
    files.set(`worker/${entry.name}`, readFileSync(join(folder, entry.name)));
  }
  const left = leftovers(files);
  if (left.length > 0) {
    throw new BrokenRelease(
      `target/release-worker has files of an earlier build: ${left.join(', ')}. Delete that folder, and run npm run release:build again.`,
    );
  }
  return files;
}

function collectWeb(dir: string, rel: string, files: Map<string, Uint8Array>): void {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const path = rel === '' ? entry.name : `${rel}/${entry.name}`;
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      collectWeb(full, path, files);
    } else if (entry.isFile()) {
      files.set(`web/${path}`, readFileSync(full));
    }
  }
}

function readWeb(root: string): Map<string, Uint8Array> {
  const folder = join(root, 'web/dist');
  if (!existsSync(folder)) {
    throw new BrokenRelease('web/dist is missing. Run npm run build:web first.');
  }
  const files = new Map<string, Uint8Array>();
  collectWeb(folder, '', files);
  return files;
}

function comparePaths(a: string, b: string): number {
  if (a < b) {
    return -1;
  }
  return a > b ? 1 : 0;
}

function buildManifest(input: ManifestInput, files: Files): Manifest {
  const entries = [...files.entries()].sort(([a], [b]) => comparePaths(a, b));
  const listed: ReleaseFile[] = entries.map(([path, bytes]) => ({
    path,
    bytes: bytes.length,
    sha256: sha256Hex(bytes),
  }));
  return {
    format: 1,
    version: input.version,
    schema_version: input.schema,
    upgrades_from: input.upgradesFrom,
    is_security: input.isSecurity,
    notes: input.notes,
    settings: SETTINGS,
    worker: input.worker,
    files: listed,
  };
}

function writeFolder(folder: string, manifest: Uint8Array, files: Files): void {
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, MANIFEST), manifest);
  for (const [path, bytes] of files) {
    const to = join(folder, path);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, bytes);
  }
}

/** From now on, databases in use may have seen these steps, so the hooks must know them. */
function checkSteps(): void {
  for (const { what, list, released } of DATABASES) {
    const [problem] = notWrittenDown(stepsIn(list), readFileSync(released, 'utf8'));
    const committed = spawnSync('git', ['diff', '--quiet', 'HEAD', '--', released]);
    if (problem === undefined && committed.status !== 0) {
      throw new BrokenRelease(`Commit ${released} first, so that the hooks protect these steps.`);
    }
    if (problem !== undefined) {
      throw new BrokenRelease(
        `The database of ${what}: ${problem}. Run npm run release:steps, and commit what it writes.`,
      );
    }
  }
}

function pack(args: readonly string[]): void {
  const options = parseArgs(args);
  const root = resolve(import.meta.dirname, '../..');
  const notes = readFileSync(options.notesFile, 'utf8').trim();
  checkSteps();
  const migrationsFolder = join(root, 'crates/store/migrations');
  const migrationsRs = readFileSync(join(root, 'crates/store/src/migrations.rs'), 'utf8');
  const schema = schemaVersion(readdirSync(migrationsFolder), migrationsRs);
  const worker = workerSettingsFromConfig(root);
  const files = new Map<string, Uint8Array>([...readWorker(root), ...readWeb(root)]);
  const manifest = buildManifest(
    {
      version: options.version,
      notes,
      schema,
      upgradesFrom: options.upgradesFrom,
      isSecurity: options.security,
      worker,
    },
    files,
  );
  const manifestBytes = writeManifest(manifest);
  readManifest(manifestBytes);
  const folder = join(root, 'target/releases', `openmind-${options.version}`);
  writeFolder(folder, manifestBytes, files);
  const shown = relative(root, folder);
  console.log(`${shown}: ${files.size} files, manifest SHA-256 ${sha256Hex(manifestBytes)}`);
}

try {
  pack(process.argv.slice(2));
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
