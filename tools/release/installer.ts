import { spawnSync } from 'node:child_process';
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, relative, resolve } from 'node:path';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, isList, parseJson, type Json } from '../../deploy/src/json.ts';
import { openRelease } from '../../deploy/src/release.ts';
import { TRUSTED_KEYS } from '../../deploy/src/trusted-keys.ts';
import { refuseUnusableKeys } from './parts.ts';

const USAGE = 'Usage: node tools/release/installer.ts <signed package> | --trial';
const PACKED_FILES = ['LICENSE', 'README.md', 'dist/openmind-host.js', 'package.json'];
const PROGRAM = 'dist/openmind-host.js';

type Options = { readonly trial: true } | { readonly trial: false; readonly release: string };

interface Packed {
  readonly filename: string;
  readonly files: readonly string[];
}

function parseArgs(args: readonly string[]): Options {
  const [only, extra] = args;
  if (extra !== undefined) {
    throw new BrokenRelease(USAGE);
  }
  if (only === '--trial') {
    return { trial: true };
  }
  if (only === undefined || only.startsWith('-')) {
    throw new BrokenRelease(USAGE);
  }
  return { trial: false, release: only };
}

function checkDeployCommitted(root: string): void {
  const result = spawnSync('git', ['status', '--porcelain', '--', 'deploy'], {
    cwd: root,
    encoding: 'utf8',
  });
  if (result.error !== undefined || result.status !== 0 || result.stdout.trim() !== '') {
    throw new BrokenRelease(
      'Commit deploy/ first, so that what people run is what the repository shows.',
    );
  }
}

function checkPackage(release: string): void {
  const path = resolve(release);
  if (!existsSync(path)) {
    throw new BrokenRelease(`The release file ${release} does not exist.`);
  }
  openRelease(new Uint8Array(readFileSync(path)), TRUSTED_KEYS);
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

function packageJson(root: string, trial: boolean): Uint8Array {
  const parsed = parseJson(readFileSync(join(root, 'deploy/package.json'), 'utf8'));
  if (!isFields(parsed)) {
    throw new BrokenRelease('Could not read deploy/package.json.');
  }
  const kept: Record<string, Json> = {};
  for (const [key, value] of Object.entries(parsed)) {
    if (key !== 'private' || trial) {
      kept[key] = value;
    }
  }
  return new TextEncoder().encode(`${JSON.stringify(kept, null, 2)}\n`);
}

function stage(root: string, folder: string, trial: boolean): void {
  writeFileSync(join(folder, 'package.json'), packageJson(root, trial));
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
  const root = resolve(import.meta.dirname, '../..');
  if (!options.trial) {
    refuseUnusableKeys(TRUSTED_KEYS);
    checkDeployCommitted(root);
    checkPackage(options.release);
  }
  build(root);
  // Apart, so that a trial never lies where the one to publish is looked for.
  const destination = join(root, options.trial ? 'target/trial' : 'target/releases');
  const folder = mkdtempSync(join(tmpdir(), 'openmind-host-'));
  try {
    stage(root, folder, options.trial);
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
