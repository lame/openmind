import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, symlinkSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { run } from './main.ts';
import { createFakeWorld } from './testing.ts';

describe('main', () => {
  it('shows a short help without a command or with --help, and exits 0', async () => {
    const fake = createFakeWorld();
    expect(await run([], fake)).toBe(0);
    const text = fake.lines.join('\n');
    expect(text).toContain('Usage:');
    expect(text).toContain('openmind-host create');
    expect(text).toContain('openmind-host doctor');
    expect(text).toContain('openmind-host upgrade');
    expect(text).toContain('openmind-host go-back');
    expect(text).toContain('openmind-host backup');
    expect(text).toContain('--name');
    expect(text).toContain('--account');
    const other = createFakeWorld();
    expect(await run(['--help'], other)).toBe(0);
    expect(await run(['upgrade', '--help'], other)).toBe(0);
    expect(other.wranglerCalls).toEqual([]);
  });

  it('refuses unknown commands, unknown options, bad names and missing values with exit 2', async () => {
    const cases: readonly (readonly string[])[] = [
      ['frobnicate'],
      ['create', '--mystery', 'x'],
      ['create', '--name'],
      ['create', '--name', 'Bad_Name'],
      ['create', '--name', 'a'.repeat(41)],
      ['create', '--domain', 'not a host'],
      ['doctor', '--domain', 'book.example.com'],
      ['go-back', '--release', 'release.tar.gz'],
      ['backup', 'extra'],
      ['backup', '--without-backup'],
      ['backup', '--yes'],
      ['restore', '--yes'],
      ['restore', '--then', 'send'],
      ['held', '--then', 'perhaps'],
      ['upgrade', '--root-secret', 'root.txt'],
    ];
    for (const args of cases) {
      const fake = createFakeWorld();
      expect(await run(args, fake), args.join(' ')).toBe(2);
      expect(fake.wranglerCalls, args.join(' ')).toEqual([]);
      expect(fake.lines.join('\n').length, args.join(' ')).toBeGreaterThan(0);
    }
  });

  it('accepts common options before or after the command', async () => {
    const fake = createFakeWorld();
    expect(await run(['--name', 'other', 'backup'], fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('no Worker named other');
  });

  it('prints its usage when started through a link, as npm starts it', () => {
    const folder = mkdtempSync(join(tmpdir(), 'openmind-main-test-'));
    try {
      const link = join(folder, 'openmind-host');
      symlinkSync(resolve(import.meta.dirname, 'main.ts'), link);
      const result = spawnSync(process.execPath, [link, '--help'], { encoding: 'utf8' });
      expect(result.status, result.stderr).toBe(0);
      expect(result.stdout).toContain('Usage:');
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });
});
