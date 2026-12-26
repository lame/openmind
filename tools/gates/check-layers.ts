import { execFileSync } from 'node:child_process';
import { report } from './files.ts';
import { crossings, readPackages } from './layers.ts';

const metadata = execFileSync('cargo', ['metadata', '--format-version', '1', '--no-deps'], {
  encoding: 'utf8',
  maxBuffer: 50_000_000,
});
report('check-layers', crossings(readPackages(metadata)));
