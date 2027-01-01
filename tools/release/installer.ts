import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, isList, parseJson, type Json } from '../../deploy/src/json.ts';
import { TRUSTED_KEYS } from '../../deploy/src/trusted-keys.ts';
import { mayPublish } from './parts.ts';

const PACKED_FILES = ['LICENSE', 'README.md', 'dist/openmind-host.js', 'package.json'];
const PROGRAM = 'dist/openmind-host.js';

interface Options {
  readonly trial: boolean;
}

interface Packed {
  readonly filename: string;
  readonly files: readonly string[];
}

function parseArgs(args: readonly string[]): Options {
  let trial = false;
  for (const arg of args) {
    if (arg === '--trial') {
      trial = true;
    } else {
      throw new BrokenRelease('Usage: node tools/release/installer.ts [--trial]');
    }
  }
  return { trial };
}

function checkKeys(trial: boolean): void {
  if (!mayPublish(TRUSTED_KEYS, trial)) {
    throw new BrokenRelease(
      'deploy/src/trusted-keys.ts names no key, so an installer would trust no release. Put the public half of the release key into it first, or run with --trial.',
    );
  }
}

function viteBin(): string {
  const require = createRequire(import.meta.url);
  const packagePath = require.resolve('vite/package.json');
  const parsed = parseJson(readFileSync(packagePath, 'utf8'));
  if (!isFields(parsed)) {
    throw new BrokenRelease('Could not read the vite package.json. Run npm install and try again.');
  }
  const bin = parsed['bin'];
  if (!isFields(bin) || typeof bin['vite'] !== 'string') {
    throw new BrokenRelease('The vite package has no vite program. Run npm install again.');
  }
  return resolve(dirname(packagePath), bin['vite']);
}

function build(root: string): void {
  const result = spawnSync(process.execPath, [viteBin(), 'build', 'deploy'], {
    cwd: root,
    encoding: 'utf8',
  });
  if (result.error === undefined && result.status === 0) {
    return;
  }
  const reason = result.error?.message ?? `vite exited with ${result.status ?? 'a signal'}`;
  const output = [result.stdout, result.stderr].join('').trim();
  throw new BrokenRelease(`The build failed: ${reason}\n${output}`);
}

function packageJson(root: string): Uint8Array {
  const parsed = parseJson(readFileSync(join(root, 'deploy/package.json'), 'utf8'));
  if (!isFields(parsed)) {
    throw new BrokenRelease('Could not read deploy/package.json.');
  }
  const kept: Record<string, Json> = {};
  for (const [key, value] of Object.entries(parsed)) {
    if (key !== 'private') {
      kept[key] = value;
    }
  }
  return new TextEncoder().encode(`${JSON.stringify(kept, null, 2)}\n`);
}

function stage(root: string, folder: string): void {
  writeFileSync(join(folder, 'package.json'), packageJson(root));
  copyFileSync(join(root, 'deploy/README.md'), join(folder, 'README.md'));
  copyFileSync(join(root, 'LICENSE'), join(folder, 'LICENSE'));
  mkdirSync(join(folder, 'dist'));
  copyFileSync(join(root, 'deploy', PROGRAM), join(folder, PROGRAM));
}

function packedFiles(stdout: string): Packed | null {
  const parsed = parseJson(stdout);
  if (!isList(parsed)) {
    return null;
  }
  const first = parsed[0];
  if (!isFields(first) || typeof first['filename'] !== 'string' || !isList(first['files'])) {
    return null;
  }
  const files: string[] = [];
  for (const file of first['files']) {
    if (!isFields(file) || typeof file['path'] !== 'string') {
      return null;
    }
    files.push(file['path']);
  }
  return { filename: first['filename'], files };
}

function checkFiles(files: readonly string[]): void {
  const sorted = [...files].sort();
  if (
    sorted.length !== PACKED_FILES.length ||
    sorted.some((path, index) => path !== PACKED_FILES[index])
  ) {
    throw new BrokenRelease(
      `The package holds ${sorted.join(', ') || 'nothing'}, but it must hold exactly ${PACKED_FILES.join(', ')}.`,
    );
  }
}

function pack(folder: string, destination: string): Packed {
  mkdirSync(destination, { recursive: true });
  const result = spawnSync(
    'npm',
    ['pack', '--json', '--pack-destination', destination, '--ignore-scripts'],
    { cwd: folder, encoding: 'utf8' },
  );
  if (result.error !== undefined || result.status !== 0) {
    const reason = result.error?.message ?? `npm exited with ${result.status ?? 'a signal'}`;
    const output = [result.stdout, result.stderr].join('').trim();
    throw new BrokenRelease(`npm pack failed: ${reason}\n${output}`);
  }
  const packed = packedFiles(result.stdout);
  if (packed === null) {
    throw new BrokenRelease('npm pack did not say what it packed.');
  }
  checkFiles(packed.files);
  return packed;
}

function makeInstaller(args: readonly string[]): void {
  const options = parseArgs(args);
  checkKeys(options.trial);
  const root = resolve(import.meta.dirname, '../..');
  build(root);
  // Apart, so that a trial never lies where the one to publish is looked for.
  const destination = join(root, options.trial ? 'target/trial' : 'target/releases');
  const folder = mkdtempSync(join(tmpdir(), 'openmind-host-'));
  try {
    stage(root, folder);
    const packed = pack(folder, destination);
    const path = join(destination, packed.filename);
    const shown = relative(process.cwd(), path) || path;
    console.log(shown);
    console.log(
      options.trial
        ? 'A trial. Do not publish it.'
        : `Publish it with: npm publish ./${shown} --access public`,
    );
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

try {
  makeInstaller(process.argv.slice(2));
} catch (error) {
  console.error(error instanceof BrokenRelease ? error.message : error);
  process.exitCode = 1;
}
