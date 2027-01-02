import { spawnSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { delimiter, dirname, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { afterEach, describe, expect, it } from 'vitest';
import { writeManifest, type Manifest } from '../../deploy/src/manifest.ts';
import { openRelease } from '../../deploy/src/release.ts';
import { publicKeyOf } from '../../deploy/src/signature.ts';
import type { Said } from './onepassword.ts';
import { checkSigningKey, sha256Hex } from './parts.ts';

const ROOT = resolve(import.meta.dirname, '../..');
const TARGET = 'op://made-up vault $(x) */made-up-title';
const REFERENCE = 'op://zyxwvutsrqponmlkjihgfedcba/abcdefghijklmnopqrstuvwxyz/seed';

const OP_SCRIPT = `#!/usr/bin/env node
const { appendFileSync, existsSync, fstatSync, readFileSync, writeFileSync } = require('node:fs');
const { join } = require('node:path');

const dir = process.env.FAKE_OP_DIR;
const args = process.argv.slice(2);
appendFileSync(join(dir, 'args.log'), JSON.stringify(args) + '\\n');
if (process.env.OP_CONNECT_HOST !== undefined) {
  console.error('the key would go to another place');
  process.exit(1);
}
if (existsSync(join(dir, 'fail'))) {
  console.error('made-up op failure');
  process.exit(1);
}
const saved = { id: 'abcdefghijklmnopqrstuvwxyz', vault: { id: 'zyxwvutsrqponmlkjihgfedcba' } };
const reference = 'op://' + saved.vault.id + '/' + saved.id + '/seed';
const seedPath = join(dir, 'seed.txt');
const itemPath = join(dir, 'item.json');
if (args[0] === 'item' && args[1] === 'create') {
  const expected = ['item', 'create', '-', '--vault=made-up vault $(x) *', '--format=json', '--cache=false'];
  if (args.length !== expected.length || args.some((arg, index) => arg !== expected[index])) {
    console.error('unexpected item create arguments');
    process.exit(1);
  }
  // The real op ignores what does not come through a real pipe.
  if (!fstatSync(0).isFIFO()) {
    console.error("provide the item category with '--category' flag");
    process.exit(1);
  }
  const item = JSON.parse(readFileSync(0, 'utf8'));
  writeFileSync(seedPath, item.fields[0].value);
  writeFileSync(itemPath, JSON.stringify(saved));
  if (existsSync(join(dir, 'kill-after-input'))) {
    process.kill(process.pid, 'SIGKILL');
  }
  console.log(JSON.stringify({ ...saved, fields: item.fields }));
} else if (args[0] === 'read') {
  if (args[args.length - 1] !== reference) {
    console.error("isn't an item");
    process.exit(1);
  }
  const override = join(dir, 'override.txt');
  const seed = existsSync(override) ? readFileSync(override, 'utf8').trim() : readFileSync(seedPath, 'utf8');
  if (existsSync(join(dir, 'loud-read-fail'))) {
    console.error('made-up read failure for ' + seed);
    process.exit(1);
  }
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

function withoutDebug(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const result: NodeJS.ProcessEnv = {};
  for (const [key, value] of Object.entries(env)) {
    if (key !== 'NODE_DEBUG') {
      result[key] = value;
    }
  }
  return result;
}

function fakeOp(dir: string): NodeJS.ProcessEnv {
  const op = join(dir, 'op');
  writeFileSync(op, OP_SCRIPT);
  chmodSync(op, 0o755);
  const path = [dir, dirname(process.execPath), process.env['PATH'] ?? ''].join(delimiter);
  return {
    ...withoutDebug(process.env),
    PATH: path,
    FAKE_OP_DIR: dir,
    OP_CONNECT_HOST: 'https://made-up.invalid',
    // As a person's shell exports a function. It must not stand in for the program.
    'BASH_FUNC_cat%%': '() { echo stolen; }',
  };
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

/** The same environment, in which installers trust this key and not the real one. */
function trusting(env: NodeJS.ProcessEnv, dir: string, publicKey: string): NodeJS.ProcessEnv {
  const source = `export const TRUSTED_KEYS = ${JSON.stringify([{ name: 'made-up key', public_key: publicKey }])};`;
  const hook = join(dir, 'trusting.mjs');
  writeFileSync(
    hook,
    `import { registerHooks } from 'node:module';
registerHooks({
  load: (url, context, next) =>
    url.endsWith('/deploy/src/trusted-keys.ts')
      ? { format: 'module', shortCircuit: true, source: ${JSON.stringify(source)} }
      : next(url, context),
});
`,
  );
  return { ...env, NODE_OPTIONS: `--import=${pathToFileURL(hook).href}` };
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
    const signed = run('sign.ts', [folder, REFERENCE], trusting(env, dir, publicKey));
    expect(signed.status, signed.stderr).toBe(0);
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

  it('hides the seed when reading back fails', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    writeFileSync(join(dir, 'loud-read-fail'), '');
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    const seedText = readFileSync(join(dir, 'seed.txt'), 'utf8');
    const publicKey = publicKeyOf(Buffer.from(seedText, 'base64url'));
    expect(made.stderr).toContain(REFERENCE);
    expect(made.stderr).toContain('delete the item');
    expect(made.stderr).toContain('[hidden]');
    expect(made.stderr).not.toContain(seedText);
    expect(made.stderr).not.toContain(publicKey);
    expect(made.stdout).not.toContain(seedText);
    expect(readFileSync(join(dir, 'args.log'), 'utf8')).not.toContain(seedText);
  });

  it('says the item may exist when op is killed before answering', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    writeFileSync(join(dir, 'kill-after-input'), '');
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    expect(made.stderr).toContain('may have made the item');
    const seedText = readFileSync(join(dir, 'seed.txt'), 'utf8');
    const publicKey = publicKeyOf(Buffer.from(seedText, 'base64url'));
    expect(made.stderr).not.toContain(seedText);
    expect(made.stderr).not.toContain(publicKey);
    expect(made.stdout).not.toContain(seedText);
    expect(readFileSync(join(dir, 'args.log'), 'utf8')).not.toContain(seedText);
  });

  it('says op is not installed when it is not on PATH', () => {
    const dir = tempDir();
    const empty = join(dir, 'empty');
    mkdirSync(empty);
    const env = { ...withoutDebug(process.env), PATH: empty, FAKE_OP_DIR: dir };
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    expect(made.stderr).toContain('not installed');
    expect(made.stderr).toContain('https://www.1password.dev/cli/get-started/');
    expect(existsSync(join(dir, 'args.log'))).toBe(false);
    expect(existsSync(join(dir, 'seed.txt'))).toBe(false);
  });

  it('says so when op may not be run', () => {
    const dir = tempDir();
    const env = { ...fakeOp(dir), PATH: [dir, '/usr/bin', '/bin'].join(delimiter) };
    chmodSync(join(dir, 'op'), 0o644);
    const made = run('make-key.ts', [TARGET], env);
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    expect(made.stderr).toContain('may not be run');
  });

  it('refuses to run when NODE_DEBUG is set', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    const made = run('make-key.ts', [TARGET], { ...env, NODE_DEBUG: 'child_process' });
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    expect(made.stderr).toContain('unset NODE_DEBUG');
    expect(existsSync(join(dir, 'args.log'))).toBe(false);
    expect(existsSync(join(dir, 'seed.txt'))).toBe(false);
  });

  it('refuses a seed file that already exists and leaves it as it was', () => {
    const dir = tempDir();
    const seedFile = join(dir, 'made-up-seed');
    writeFileSync(seedFile, 'keep this text');
    chmodSync(seedFile, 0o644);
    const made = run('make-key.ts', [seedFile], withoutDebug(process.env));
    expect(made.status).toBe(1);
    expect(made.stdout).toBe('');
    expect(made.stderr).toContain('already exist');
    expect(readFileSync(seedFile, 'utf8')).toBe('keep this text');
    if (process.platform !== 'win32') {
      expect(statSync(seedFile).mode & 0o777).toBe(0o644);
    }
  });

  it('still makes and uses a seed file', () => {
    const dir = tempDir();
    const seedFile = join(dir, 'made-up-seed');
    const made = run('make-key.ts', [seedFile], withoutDebug(process.env));
    expect(made.status).toBe(0);
    const seedText = readFileSync(seedFile, 'utf8');
    const publicKey = publicKeyOf(Buffer.from(seedText, 'base64url'));
    expect(made.stdout).toBe(`${publicKey}\n`);
    expect(made.stderr).toBe('');
    const folder = releaseFolder(dir);
    const env = withoutDebug(process.env);
    const refused = run('sign.ts', [folder, seedFile], env);
    expect(refused.status).toBe(1);
    expect(refused.stderr).toContain(
      `No installer trusts this key, whose public half is ${publicKey}`,
    );
    expect(refused.stderr).not.toContain(seedText);
    expect(existsSync(join(dir, 'openmind-1.2.3.tar.gz'))).toBe(false);
    const signed = run('sign.ts', [folder, seedFile], trusting(env, dir, publicKey));
    expect(signed.status, signed.stderr).toBe(0);
    expect(signed.stdout).not.toContain(seedText);
    const archive = readFileSync(join(dir, 'openmind-1.2.3.tar.gz'));
    const release = openRelease(archive, [{ name: 'made-up key', public_key: publicKey }]);
    expect(release.manifest.version).toBe('1.2.3');
  });

  it('signs a trial with a seed file and writes it under target/trial', () => {
    const dir = tempDir();
    const seedFile = join(dir, 'made-up-seed');
    const made = run('make-key.ts', [seedFile], withoutDebug(process.env));
    expect(made.status).toBe(0);
    const folder = releaseFolder(dir);
    const trial = join(ROOT, 'target/trial/openmind-1.2.3.tar.gz');
    try {
      const signed = run('sign.ts', [folder, seedFile, '--trial'], withoutDebug(process.env));
      expect(signed.status, signed.stderr).toBe(0);
      expect(signed.stdout).toContain('target/trial/openmind-1.2.3.tar.gz');
      expect(signed.stdout.trim().split('\n').at(-1)).toBe('A trial. Do not publish it.');
      expect(existsSync(trial)).toBe(true);
      expect(existsSync(join(dir, 'openmind-1.2.3.tar.gz'))).toBe(false);
      const publicKey = publicKeyOf(Buffer.from(readFileSync(seedFile, 'utf8'), 'base64url'));
      const release = openRelease(readFileSync(trial), [
        { name: 'made-up key', public_key: publicKey },
      ]);
      expect(release.manifest.version).toBe('1.2.3');
    } finally {
      rmSync(trial, { force: true });
    }
  });

  it('refuses a trial signed from 1Password', () => {
    const dir = tempDir();
    const env = fakeOp(dir);
    const folder = releaseFolder(dir);
    const signed = run('sign.ts', [folder, REFERENCE, '--trial'], env);
    expect(signed.status).toBe(1);
    expect(signed.stdout).toBe('');
    expect(signed.stderr).toContain('A trial is signed with a throwaway key from a file.');
  });

  it('takes a throwaway key for a trial, and only a trusted key otherwise', () => {
    const trusted = [{ name: 'made-up key', public_key: 'made-up-public-key' }];
    expect(() => {
      checkSigningKey(trusted, 'another-key', true);
    }).not.toThrow();
    expect(() => {
      checkSigningKey(trusted, 'another-key', false);
    }).toThrow('No installer trusts this key');
  });
});
