import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { report } from './files.ts';
import { compare, fromCargo, fromNpm, lines, type Finding } from './packages.ts';

const MAX_BUFFER = 64 * 1024 * 1024;
/** `cargo audit` asks again without end when it can't reach the index of crates. */
const TIMEOUT_MS = 90_000;
const FILES = ['Cargo.lock', 'package.json', 'package-lock.json'];

/** Both tools end with 1 when they found something. Whatever else went wrong stops the check. */
function ask(folder: string, command: string, args: readonly string[]): string {
  const { status, stdout, stderr, error } = spawnSync(command, args, {
    cwd: folder,
    encoding: 'utf8',
    timeout: TIMEOUT_MS,
    maxBuffer: MAX_BUFFER,
  });
  if (error !== undefined || (status !== 0 && status !== 1) || stdout.trim() === '') {
    throw new Error(`${command} ${args.join(' ')} failed: ${error?.message ?? stderr}`);
  }
  return stdout;
}

/**
 * Asks in a folder that holds only the lock files. In ours, an `.npmrc` or `.cargo/audit.toml` could
 * silence the tools, and what they leave out would look like "nothing found".
 */
function findings(): Finding[] {
  const folder = mkdtempSync(join(tmpdir(), 'packages-'));
  try {
    for (const file of FILES) {
      copyFileSync(file, join(folder, file));
    }
    return [
      ...fromCargo(ask(folder, 'cargo-audit', ['audit', '--json'])),
      ...fromNpm(ask(folder, 'npm', ['audit', '--package-lock-only', '--json'])),
    ];
  } finally {
    rmSync(folder, { recursive: true });
  }
}

// eslint-disable-next-line no-restricted-syntax -- An exception ends on a day
const today = new Date().toISOString().slice(0, 10);
const outcome = compare(findings(), readFileSync('docs/package-exceptions.md', 'utf8'), today);
report('check-packages', lines(outcome, process.argv.includes('--public')));
