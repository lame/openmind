import { spawn } from 'node:child_process';
import { constants } from 'node:os';

const STOPS = ['SIGINT', 'SIGTERM', 'SIGHUP'] as const;

/**
 * Starts this program once more with other settings, and ends as it ends. Whoever stops this one
 * stops the other too. `null` if it could not start.
 */
export function again(
  typed: readonly string[],
  env: Readonly<Record<string, string | undefined>>,
): Promise<number | null> {
  return new Promise((resolve) => {
    const words = ['--disable-warning=UNDICI-EHPA', ...process.execArgv, ...typed];
    const started = spawn(process.execPath, words, { env, stdio: 'inherit' });
    for (const stop of STOPS) {
      process.on(stop, () => started.kill(stop));
    }
    started.on('error', () => {
      resolve(null);
    });
    started.on('exit', (code, signal) => {
      // As a shell counts it.
      resolve(code ?? 128 + (signal === null ? 0 : constants.signals[signal]));
    });
  });
}
