import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { cli } from './cli.ts';
import { withProxy } from './proxy.ts';
import { real } from './real.ts';

const typed = process.argv.slice(2);
const version = /"version": "([^"]+)"/.exec(
  readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
)?.[1];

const env = withProxy(process.env);
if (env === null) {
  // Not process.exit(), which could cut off what is still being printed.
  process.exitCode = await cli(real, version ?? '', typed);
} else {
  // Node reads this setting only when it starts, so it starts once more.
  const all = [
    '--disable-warning=UNDICI-EHPA',
    ...process.execArgv,
    process.argv[1] ?? '',
    ...typed,
  ];
  process.exitCode = spawnSync(process.execPath, all, { env, stdio: 'inherit' }).status ?? 1;
}
