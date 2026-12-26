import { execFileSync, spawnSync } from 'node:child_process';
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

export interface Attempt {
  readonly made: boolean;
  readonly output: string;
}

/** A copy of this repository as it is on disk now, with its hooks, where a test can commit. */
export class Copy {
  private readonly folder = mkdtempSync(join(tmpdir(), 'openmind-hooks-'));

  constructor() {
    const listed = execFileSync('git', ['ls-files', '-z', '-co', '--exclude-standard']);
    // A file that was deleted, but not yet staged as deleted, is still listed.
    for (const path of listed
      .toString()
      .split('\0')
      .filter((name) => name && existsSync(name))) {
      cpSync(path, join(this.folder, path));
    }
    symlinkSync(resolve('node_modules'), join(this.folder, 'node_modules'));
    this.git('init', '--quiet');
    this.git('config', 'user.name', 'Test');
    this.git('config', 'user.email', 'test@example.com');
    this.git('config', 'commit.gpgsign', 'false');
    this.git('add', '--all');
    this.git('commit', '--quiet', '--message', 'Start');
    execFileSync('npx', ['--no-install', 'lefthook', 'install'], { cwd: this.folder });
  }

  /**
   * Tries to commit these files on top of the start, then goes back to the start. The gates with the
   * tag or the names `without`, with commas between them, are left out, as in the check `lint`.
   */
  commit(files: Readonly<Record<string, string>>, without = ''): Attempt {
    for (const [path, text] of Object.entries(files)) {
      mkdirSync(dirname(join(this.folder, path)), { recursive: true });
      writeFileSync(join(this.folder, path), text);
    }
    this.git('add', '--all');
    const start = this.git('rev-parse', 'HEAD');
    const { status, stdout, stderr } = spawnSync('git', ['commit', '--message', 'Try'], {
      cwd: this.folder,
      encoding: 'utf8',
      env: {
        ...process.env,
        CARGO_TARGET_DIR: resolve('target/hooks'),
        LEFTHOOK_EXCLUDE: without,
        NO_COLOR: '1',
      },
    });
    this.git('reset', '--quiet', '--hard', start);
    return { made: status === 0, output: stdout + stderr };
  }

  remove(): void {
    rmSync(this.folder, { recursive: true });
  }

  private git(...words: string[]): string {
    return execFileSync('git', words, { cwd: this.folder, encoding: 'utf8' }).trim();
  }
}
