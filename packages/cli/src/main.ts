import { readFileSync } from 'node:fs';
import { again } from './again.ts';
import { cli } from './cli.ts';
import { withProxy } from './proxy.ts';
import { real } from './real.ts';

const typed = process.argv.slice(2);
const version = /"version": "([^"]+)"/.exec(
  readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
)?.[1];

const env = withProxy(process.env);
// Node reads this setting only when it starts, so it starts once more.
const ended = env === null ? null : await again([process.argv[1] ?? '', ...typed], env);
// Not process.exit(), which could cut off what is still being printed.
process.exitCode = ended ?? (await cli(real, version ?? '', typed));
