import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, parseJson } from '../../deploy/src/json.ts';
import { makeRelease } from '../../deploy/src/release-fixture.ts';
import { publicKeyOf } from '../../deploy/src/signature.ts';
import { TRUSTED_KEYS } from '../../deploy/src/trusted-keys.ts';
import { WRANGLER_VERSION } from '../../deploy/src/wrangler-version.ts';
import { refuseUnusableKeys } from './parts.ts';

const ROOT = resolve(import.meta.dirname, '../..');
const USAGE = 'Usage: node tools/release/installer.ts <signed package> | --trial';
const created: string[] = [];

function tempDir(): string {
  const dir = mkdtempSync(join(tmpdir(), 'openmind-installer-test-'));
  created.push(dir);
  return dir;
}

afterEach(() => {
  for (const dir of created.splice(0)) {
    rmSync(dir, { recursive: true, force: true });
  }
});

function runInstaller(args: readonly string[]): {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
} {
  const cache = tempDir();
  const result = spawnSync(process.execPath, [join(ROOT, 'tools/release/installer.ts'), ...args], {
    cwd: ROOT,
    encoding: 'utf8',
    env: { ...process.env, NPM_CONFIG_CACHE: cache },
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

function madeUpPackage(): string {
  const path = join(tempDir(), 'openmind-1.2.3.tar.gz');
  const archive = makeRelease({ version: '1.2.3', seed: new Uint8Array(32).fill(9) }).archive;
  writeFileSync(path, archive);
  return path;
}

function nonNodeImports(text: string): readonly string[] {
  return text
    .split('\n')
    .filter((line) => /^(?:import|export)\b/u.test(line) || /\bimport\s*\(\s*['"]/u.test(line))
    .filter((line) => {
      const source = /(?:from\s+|import\s*\(\s*|import\s+)['"]([^'"]+)['"]/u.exec(line)?.[1];
      return source !== undefined && !source.startsWith('node:');
    });
}

describe('refuseUnusableKeys', () => {
  const good = publicKeyOf(new Uint8Array(32).fill(5));

  it('refuses no key, or a malformed or cut-short key, and names the key', () => {
    expect(() => {
      refuseUnusableKeys([]);
    }).toThrow(BrokenRelease);
    expect(() => {
      refuseUnusableKeys([]);
    }).toThrow(/deploy\/src\/trusted-keys\.ts/);
    expect(() => {
      refuseUnusableKeys([{ name: 'made-up key', public_key: 'not-a-key!' }]);
    }).toThrow('made-up key');
    expect(() => {
      refuseUnusableKeys([{ name: 'a cut-short key', public_key: good.slice(0, -1) }]);
    }).toThrow('a cut-short key');
  });

  it('accepts a whole public key', () => {
    expect(() => {
      refuseUnusableKeys([{ name: 'made-up key', public_key: good }]);
    }).not.toThrow();
  });
});

describe('installer', () => {
  it('asks for exactly a signed package or --trial', () => {
    const none = runInstaller([]);
    expect(none.status).toBe(1);
    expect(none.stdout).toBe('');
    expect(none.stderr).toContain(USAGE);
    const both = runInstaller(['package.tar.gz', '--trial']);
    expect(both.status).toBe(1);
    expect(both.stdout).toBe('');
    expect(both.stderr).toContain(USAGE);
  });

  it('always refuses a missing or wrongly signed package', () => {
    const missing = runInstaller([join(tempDir(), 'missing.tar.gz')]);
    expect(missing.status).toBe(1);
    expect(missing.stdout).toBe('');
    if (TRUSTED_KEYS.length === 0) {
      expect(missing.stderr).toContain('deploy/src/trusted-keys.ts');
    }
    const wrong = runInstaller([madeUpPackage()]);
    expect(wrong.status).toBe(1);
    expect(wrong.stdout).toBe('');
    if (TRUSTED_KEYS.length === 0) {
      expect(wrong.stderr).toContain('deploy/src/trusted-keys.ts');
    }
  });

  it('makes a trial package that runs through a link and imports only Node', () => {
    const result = runInstaller(['--trial']);
    expect(result.status, result.stderr).toBe(0);
    const lines = result.stdout.trim().split('\n');
    expect(lines.at(-1)).toBe('A trial. Do not publish it.');
    const tarball = resolve(ROOT, lines[0] ?? '');
    expect(existsSync(tarball)).toBe(true);
    const folder = tempDir();
    const extracted = spawnSync('tar', ['-xzf', tarball, '-C', folder], { encoding: 'utf8' });
    expect(extracted.status, extracted.stderr).toBe(0);
    const pkg = join(folder, 'package');
    const parsed = parseJson(readFileSync(join(pkg, 'package.json'), 'utf8'));
    if (!isFields(parsed)) {
      throw new Error('package.json is not an object.');
    }
    expect(parsed['private']).toBe(true);
    const bin = parsed['bin'];
    if (!isFields(bin)) {
      throw new Error('package.json has no bin.');
    }
    expect(bin['openmind-host']).toBe('dist/openmind-host.js');
    const dependencies = parsed['dependencies'];
    if (!isFields(dependencies)) {
      throw new Error('package.json has no dependencies.');
    }
    expect(dependencies['wrangler']).toBe(WRANGLER_VERSION);
    const program = readFileSync(join(pkg, 'dist/openmind-host.js'), 'utf8');
    expect(nonNodeImports(program)).toEqual([]);
    const link = join(folder, 'openmind-host');
    symlinkSync(join(pkg, 'dist/openmind-host.js'), link);
    const helped = spawnSync(process.execPath, [link, '--help'], { encoding: 'utf8' });
    expect(helped.status).toBe(0);
    expect(helped.stdout).toContain('Usage:');
  }, 60_000);
});
