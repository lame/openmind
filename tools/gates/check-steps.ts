import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { experimental_readRawConfig } from 'wrangler';
import { parseJson, isFields } from '../../deploy/src/json.ts';
import { DATABASES, stepsIn } from '../upgrades/steps.ts';
import { report, trackedFiles } from './files.ts';
import {
  changedSteps,
  readableTooEarly,
  releasedList,
  risksIn,
  shorterThan,
  unlistedRisks,
} from './steps.ts';
import { KEEPERS, risksInSettings } from './stores.ts';

// Refuses a step, or settings of a Worker, that could lose the data of a database in use, hold everyone
// up, or make an upgrade fail, unless docs/risky-steps.md says why it is right.
// With --released it writes down the steps that go out with a release. It only adds to the lists.

const READABLE = /const READABLE_FROM: i64 = (\d+);/;

const databases = DATABASES.map(({ what, list, released }) => ({
  what,
  released,
  steps: stepsIn(list),
  readable: Number(READABLE.exec(readFileSync(list, 'utf8'))?.[1] ?? '0'),
}));

const workers = trackedFiles()
  .map(({ path }) => path)
  .filter((path) => /^crates\/.*\bwrangler\.(?:jsonc?|toml)$/.test(path));

function risksOf(config: string) {
  const settings = parseJson(JSON.stringify(experimental_readRawConfig({ config }).rawConfig));
  return isFields(settings)
    ? risksInSettings(config, settings)
    : [{ place: config, kind: 'cannot be', what: 'read' }];
}

/** As it was in the commit before. A list that is new has none. */
function inTheCommitBefore(path: string): string {
  const shown = spawnSync('git', ['show', `HEAD:${path}`], { encoding: 'utf8' });
  return shown.status === 0 ? shown.stdout : '';
}

const changed = databases.flatMap(({ what, steps, released }) => {
  const list = readFileSync(released, 'utf8');
  const problems = [
    ...changedSteps(steps, list),
    ...shorterThan(list, inTheCommitBefore(released)),
  ];
  return problems.map((problem) => `${what}: ${problem}`);
});

const moved = Object.values(KEEPERS)
  .map(({ object }) => object)
  .filter(([file, line]) => !readFileSync(file, 'utf8').includes(line))
  .map(([file, line]) => `${file} no longer says ${line}: under another name is an empty database`);

if (process.argv.includes('--released') && changed.length === 0) {
  for (const { steps, released } of databases) {
    writeFileSync(released, releasedList(steps));
  }
}

report('check-steps', [
  ...changed,
  ...moved,
  ...databases.flatMap(({ steps, readable }) => readableTooEarly(steps, readable)),
  ...unlistedRisks(
    [...databases.flatMap(({ steps }) => risksIn(steps)), ...workers.flatMap(risksOf)],
    readFileSync('docs/risky-steps.md', 'utf8'),
  ),
]);
