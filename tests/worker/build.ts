import { execFileSync } from 'node:child_process';

/** Compiles both Workers for the tests, without the slow size optimisation of a release. */
export default function build(): void {
  for (const folder of ['tests/worker', 'crates/api']) {
    execFileSync('worker-build', ['--dev'], { cwd: folder, stdio: ['ignore', 'ignore', 'pipe'] });
  }
}
