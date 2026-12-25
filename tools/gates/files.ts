import { execFileSync } from 'node:child_process';
import { readFileSync, statSync } from 'node:fs';

export interface SourceFile {
  readonly path: string;
  readonly bytes: number;
  readonly text: string;
}

/** Every file git tracks and that still exists, with its text. Run from the top folder. */
export function trackedFiles(): SourceFile[] {
  const listed = execFileSync('git', ['ls-files', '-z', '--cached'], { encoding: 'utf8' });
  return listed
    .split('\0')
    .filter((path) => path !== '' && statSync(path, { throwIfNoEntry: false })?.isFile() === true)
    .map((path) => {
      const body = readFileSync(path);
      return { path, bytes: body.length, text: body.includes(0) ? '' : body.toString('utf8') };
    });
}

/** Prints each problem and makes the process fail if there is one. */
export function report(gate: string, problems: readonly string[]): void {
  for (const problem of problems) {
    console.error(`${gate}: ${problem}`);
  }
  process.exitCode = problems.length === 0 ? 0 : 1;
}
