import { spawnSync } from 'node:child_process';
import { existsSync, mkdtempSync, readFileSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { isFields, parseJson } from '../../deploy/src/json.ts';
import { TRUSTED_KEYS } from '../../deploy/src/trusted-keys.ts';
import { WRANGLER_VERSION } from '../../deploy/src/wrangler-version.ts';
import { mayPublish } from './parts.ts';

const ROOT = resolve(import.meta.dirname, '../..');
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

function nonNodeImports(text: string): readonly string[] {
  return text
    .split('\n')
    .filter((line) => /^(?:import|export)\b/u.test(line) || /\bimport\s*\(\s*['"]/u.test(line))
    .filter((line) => {
      const source = /(?:from\s+|import\s*\(\s*|import\s+)['"]([^'"]+)['"]/u.exec(line)?.[1];
      return source !== undefined && !source.startsWith('node:');
    });
}

describe('installer', () => {
  it('refuses to make a package to publish before an installer trusts a key', () => {
    expect(mayPublish([], false)).toBe(false);
    expect(mayPublish([], true)).toBe(true);
    expect(mayPublish([{ name: 'made-up', public_key: 'made-up-key' }], false)).toBe(true);
    if (TRUSTED_KEYS.length > 0) {
      return;
    }
    const result = runInstaller([]);
    expect(result.status).toBe(1);
    expect(result.stdout).toBe('');
    expect(result.stderr).toContain('deploy/src/trusted-keys.ts');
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
    expect(parsed['private']).toBeUndefined();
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
