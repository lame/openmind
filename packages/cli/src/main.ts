import { readFileSync } from 'node:fs';
import { cli } from './cli.ts';
import { real } from './real.ts';

const version = /"version": "([^"]+)"/.exec(
  readFileSync(new URL('../package.json', import.meta.url), 'utf8'),
)?.[1];

// Not process.exit(), which could cut off what is still being printed.
process.exitCode = await cli(real, version ?? '', process.argv.slice(2));
