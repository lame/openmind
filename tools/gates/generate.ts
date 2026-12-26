import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import openapiTS, { astToString } from 'openapi-typescript';
import { report } from './files.ts';
import { problemTexts, readFiles, staleFiles } from './generated.ts';

// Writes the files made from the list of actions. With --check it only says which are out of date.
const files = readFiles(
  execFileSync('cargo', ['run', '--locked', '-q', '-p', 'openmind-gen'], {
    encoding: 'utf8',
    maxBuffer: 50_000_000,
  }),
);
const description = files.get('generated/openapi.json');
if (description === undefined) {
  throw new Error('openmind-gen made no API description');
}
const types = astToString(await openapiTS(description, { alphabetize: true, immutable: true }));
files.set('web/src/api/generated.ts', `// Made by \`npm run gen\`. Do not edit.\n${types}`);

files.set('packages/cli/src/generated.ts', problemTexts(description));

if (process.argv.includes('--check')) {
  report('generate', staleFiles(files, read));
} else {
  for (const [path, text] of files) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
  }
}

function read(path: string): string | null {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return null;
  }
}
