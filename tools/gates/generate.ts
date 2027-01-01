import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname } from 'node:path';
import openapiTS, { astToString } from 'openapi-typescript';
import { centsType } from './cents-type.ts';
import { report } from './files.ts';
import { problemTexts, readFiles, staleFiles } from './generated.ts';
import { moneyFields } from './money-fields.ts';
import { nextTable, readProblems } from './problems.ts';
import { kindsFile, rulesFile } from './rules.ts';
import { forSites } from './site-part.ts';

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
files.set('web/src/api/generated.ts', await typesOf(description, '../domain/cents.ts'));
files.set(
  'packages/sdk/src/generated.ts',
  await typesOf(forSites(description), './cents.ts', false),
);
files.set(
  'packages/sdk/src/next/generated.ts',
  nextTable(readProblems(files.get('generated/problems.json') ?? '')),
);
files.set('web/src/domain/rules/generated.ts', rulesFile(description));
files.set('web/src/domain/rules/kinds/generated.ts', kindsFile(description));
// As TypeScript, so that their types are checked. Only tests read them.
for (const kind of ['flag', 'typed']) {
  const from = `generated/${kind}-cases.json`;
  const cases = files.get(from);
  if (cases === undefined) {
    throw new Error(`openmind-gen made no cases: ${from}`);
  }
  files.delete(from);
  files.set(
    `web/src/testing/${kind}-cases/generated.ts`,
    `// Made by \`npm run gen\`. Do not edit.\nimport type { Cases } from './cases.ts';\n\nexport const made: Cases = ${cases.trimEnd()};\n`,
  );
}

files.set('packages/cli/src/generated.ts', problemTexts(description));
files.set('web/src/features/proposals/generated.ts', moneyFields(description));

if (process.argv.includes('--check')) {
  report('generate', staleFiles(files, read));
} else {
  for (const [path, text] of files) {
    mkdirSync(dirname(path), { recursive: true });
    writeFileSync(path, text);
  }
}

/** With `false`, a field that has a default can be left out of what is sent. */
async function typesOf(api: string, cents: string, defaultNonNullable = true): Promise<string> {
  const types = astToString(
    await openapiTS(api, {
      alphabetize: true,
      immutable: true,
      defaultNonNullable,
      transform: centsType,
    }),
  );
  return `// Made by \`npm run gen\`. Do not edit.\nimport type { Cents } from '${cents}';\n\n${types}`;
}

function read(path: string): string | null {
  try {
    return readFileSync(path, 'utf8');
  } catch {
    return null;
  }
}
