import { execFileSync } from 'node:child_process';

/** Builds the web app, and these Workers, without the slow size optimisation of a release. */
export function buildWith(folders: readonly string[]): void {
  const env = { ...process.env, NODE_ENV: 'production' };
  execFileSync('npm', ['run', '-s', 'build:web'], { env, stdio: ['ignore', 'ignore', 'pipe'] });
  for (const folder of folders) {
    execFileSync('worker-build', ['--dev'], { cwd: folder, stdio: ['ignore', 'ignore', 'pipe'] });
  }
}

export default function build(): void {
  buildWith(['tests/worker', 'crates/api', 'crates/front', 'crates/control']);
}
