import { execFileSync } from 'node:child_process';

/** Builds the web app, and both Workers for the tests, without the slow size optimisation of a release. */
export default function build(): void {
  const env = { ...process.env, NODE_ENV: 'production' };
  execFileSync('npm', ['run', '-s', 'build:web'], { env, stdio: ['ignore', 'ignore', 'pipe'] });
  for (const folder of ['tests/worker', 'crates/api', 'crates/front', 'crates/control']) {
    execFileSync('worker-build', ['--dev'], { cwd: folder, stdio: ['ignore', 'ignore', 'pipe'] });
  }
}
