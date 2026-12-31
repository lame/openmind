import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { writeManifest, type Manifest } from '../../deploy/src/manifest.ts';
import { openRelease } from '../../deploy/src/release.ts';
import { publicKeyOf } from '../../deploy/src/signature.ts';
import type { Said } from './onepassword.ts';
import { sha256Hex } from './parts.ts';

const ROOT = resolve(import.meta.dirname, '../..');
const TARGET = 'op://made-up-vault/made-up-title';
const REFERENCE = 'op://zyxwvutsrqponmlkjihgfedcba/abcdefghijklmnopqrstuvwxyz/seed';

const OP_SCRIPT = `#!/usr/bin/env node
const { appendFileSync, existsSync, readFileSync, writeFileSync } = require('node:fs');
const { join } = require('node:path');

const dir = process.env.FAKE_OP_DIR;
const args = process.argv.slice(2);
appendFileSync(join(dir, 'args.log'), JSON.stringify(args) + '\\n');
if (existsSync(join(dir, 'fail'))) {
  console.error('made-up op failure');
  process.exit(1);
}
const saved = { id: 'abcdefghijklmnopqrstuvwxyz', vault: { id: 'zyxwvutsrqponmlkjihgfedcba' } };
const seedPath = join(dir, 'seed.txt');
const itemPath = join(dir, 'item.json');
if (args[0] === 'item' && args[1] === 'create') {
  const item = JSON.parse(readFileSync(0, 'utf8'));
  writeFileSync(seedPath, item.fields[0].value);
  writeFileSync(itemPath, JSON.stringify(saved));
  console.log(JSON.stringify({ ...saved, fields: item.fields }));
} else if (args[0] === 'read') {
  const override = join(dir, 'override.txt');
  const seed = existsSync(override) ? readFileSync(override, 'utf8').trim() : readFileSync(seedPath, 'utf8');
  process.stdout.write(seed);
} else {
  console.error('unknown made-up op command');
  process.exit(1);
}
`;

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

const created: string[] = [];

function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), 'openmind-release-op-'));
  created.push(dir);
  return dir;
}

afterEach(() => {
  for (const dir of created.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function fakeOp(dir: string): NodeJS.ProcessEnv {
  const op = join(dir, 'op');
  writeFileSync(op, OP_SCRIPT);
  chmodSync(op, 0o755);
  const path = [dir, dirname(process.execPath), process.env['PATH'] ?? ''].join(delimiter);
  return { ...process.env, PATH: path, FAKE_OP_DIR: dir };
}

function run(script: string, args: readonly string[], env: NodeJS.ProcessEnv): Said {
  const result = spawnSync(process.execPath, [join(ROOT, 'tools/release', script), ...args], {
    encoding: 'utf8',
    env,
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

function releaseFolder(dir: string): string {
  const folder = join(dir, 'release');
  const files: readonly { readonly path: string; readonly bytes: Uint8Array }[] = [
    { path: 'web/index.html', bytes: encode('<html></html>') },
    { path: 'worker/index.js', bytes: encode('export default {};') },
  ];
  const manifest: Manifest = {
    format: 1,
    version: '1.2.3',
    schema_version: 1,
    upgrades_from: '1.2.3',
    is_security: false,
    notes: 'A made-up release.',
    settings: [
      { name: 'ROOT_SECRET', is_secret: true, description: 'Seals backups.' },
      { name: 'SETUP_CODE', is_secret: true, description: 'Opens the first set-up.' },
    ],
    worker: { compatibility_date: '2026-12-01' },
    files: files.map((file) => ({
      path: file.path,
      bytes: file.bytes.length,
      sha256: sha256Hex(file.bytes),
    })),
  };
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, 'manifest.json'), writeManifest(manifest));
  for (const file of files) {
    const to = join(folder, file.path);
    mkdirSync(dirname(to), { recursive: true });
    writeFileSync(to, file.bytes);
  }
  return folder;
}

describe('release tools with 1Password', () => {
  it('makes a key in 1Password and signs with the reference without showing the seed', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(0);
    const seedText = readFileSync(join(dir, 'seed.txt'), 'utf8');
    const seed = Buffer.from(seedText, 'base64url');
    expect(seed.length).toBe(32);
    expect(seedText.length).toBe(43);
    const publicKey = publicKeyOf(seed);
    expect(made.stdout).toBe(`${publicKey}\n`);
    expect(made.stderr).toContain(`npm run release:sign -- <folder> ${REFERENCE}`);
    expect(made.stdout).not.toContain(seedText);
    expect(made.stderr).not.toContain(seedText);
    expect(readFileSync(join(dir, 'args.log'), 'utf8')).not.toContain(seedText);

    writeFileSync(join(dir, 'args.log'), '');
    const folder = releaseFolder(dir);
    const signed = run('sign.ts', [folder, REFERENCE], env);
    expect(signed.status).toBe(0);
    expect(signed.stdout).toContain('Wrote');
    expect(signed.stdout).not.toContain(seedText);
    expect(signed.stderr).not.toContain(seedText);
    expect(readFileSync(join(dir, 'args.log'), 'utf8')).not.toContain(seedText);
    const archive = readFileSync(join(dir, 'openmind-1.2.3.tar.gz'));
    const release = openRelease(archive, [{ name: 'made-up key', public_key: publicKey }]);
    expect(release.manifest.version).toBe('1.2.3');
  });

  it('writes no package when op fails', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    writeFileSync(join(dir, 'fail'), '');
    const folder = releaseFolder(dir);
    const signed = run('sign.ts', [folder, REFERENCE], env);
    expect(signed.status).toBe(1);
    expect(signed.stderr).toContain('made-up op failure');
    expect(existsSync(join(dir, 'openmind-1.2.3.tar.gz'))).toBe(false);
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
  });

  it('refuses a key whose seed does not read back the same', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    const other = new Uint8Array(32).fill(9);
    const otherText = Buffer.from(other).toString('base64url');
    writeFileSync(join(dir, 'override.txt'), otherText);
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    const seedText = readFileSync(join(dir, 'seed.txt'), 'utf8');
    expect(made.stderr).toContain(REFERENCE);
    expect(made.stderr).toContain('delete the item');
    expect(made.stderr).not.toContain(seedText);
    expect(made.stderr).not.toContain(otherText);
    expect(made.stdout).not.toContain(publicKeyOf(other));
    expect(made.stdout).not.toContain(publicKeyOf(Buffer.from(seedText, 'base64url')));
  });

  it('still makes and uses a seed file', () => {
    const dir = tempDir();
    const seedFile = join(dir, 'made-up-seed');
    const made = run('make-key.ts', [seedFile], process.env);
    expect(made.status).toBe(0);
    const seedText = readFileSync(seedFile, 'utf8');
    const publicKey = publicKeyOf(Buffer.from(seedText, 'base64url'));
    expect(made.stdout).toBe(`${publicKey}\n`);
    expect(made.stderr).toBe('');
    const folder = releaseFolder(dir);
    const signed = run('sign.ts', [folder, seedFile], process.env);
    expect(signed.status).toBe(0);
    expect(signed.stdout).not.toContain(seedText);
    const archive = readFileSync(join(dir, 'openmind-1.2.3.tar.gz'));
    const release = openRelease(archive, [{ name: 'made-up key', public_key: publicKey }]);
    expect(release.manifest.version).toBe('1.2.3');
  });
});
