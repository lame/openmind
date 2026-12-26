import { readFileSync } from 'node:fs';
import { unlistedExceptions } from './exceptions.ts';
import { report, trackedFiles } from './files.ts';

// These two folders hold examples of exceptions, not exceptions.
const EXAMPLES = /^tools\/(?:gates|hooks)\//;
const files = trackedFiles().filter((file) => !EXAMPLES.test(file.path));
report(
  'check-exceptions',
  unlistedExceptions(files, readFileSync('docs/lint-exceptions.md', 'utf8')),
);
