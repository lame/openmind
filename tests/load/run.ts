// The load test of docs/design/12-build-plan.md, M1. By hand, with a release build in place:
// npm run load -- 600
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { openStudio, textAt } from '../worker/studio.ts';
import { databases, instance, start } from './instance.ts';
import { report } from './report.ts';
import { isStudio, seed } from './seed.ts';
import { run } from './traffic.ts';

const RATE = 200;
const seconds = Number(process.argv[2] ?? '600');
const folder = mkdtempSync(join(tmpdir(), 'openmind-load-'));
const now = Math.floor(performance.timeOrigin + performance.now());
const today = new Date(now).toISOString().slice(0, 10);
const say = (text: string) => process.stdout.write(`${text}\n`);

let stop = await start(folder);
const owner = await openStudio(instance);
const tag = textAt(
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' }),
  'tag_id',
);
await stop();
const file = databases(folder).find(isStudio);
if (file === undefined) {
  throw new Error('no database was found');
}
seed(file, now);
say(`The database has ${String(Math.round(statSync(file).size / 1e6))} MB.`);

stop = await start(folder);
const LIST = '/api/v1/upkeep/backups';
const newest = async (named: string) => textAt(await owner.get(LIST), 'items', 0, named);

/** Asks once a second until it is so. */
async function until(isSo: () => Promise<boolean>): Promise<void> {
  for (let tries = 0; tries < 300; tries += 1) {
    if (await isSo()) {
      return;
    }
    await sleep(1_000);
  }
  throw new Error('it took more than five minutes');
}

// A new instance makes its first backup by itself.
await until(() =>
  newest('state').then(
    (state) => state === 'checked',
    () => false,
  ),
);
const first = await newest('backup_id');
const began = performance.now();
const traffic = run(owner, { rate: RATE, seconds, today, tag });
// In the middle of it, a backup, and a restore of that one.
await sleep(seconds * 200);
const askedAt = performance.now() - began;
await owner.post(`${LIST}/make`, {});
await until(
  async () => (await newest('backup_id')) !== first && (await newest('state')) === 'checked',
);
const madeAt = performance.now() - began;
// What waited during the backup is answered first.
await sleep(10_000);
const askedAgainAt = performance.now() - began;
await owner.post(`${LIST}/try`, { backup_id: await newest('backup_id') });
// The stop after the first start may have cut a trial short. Then what was asked for is forgotten, and the
// newest backup is tried anyway. Until that is over it has no trial.
await until(() =>
  newest('trial').then(
    (trial) => trial !== 'asked',
    () => false,
  ),
);
const triedAt = performance.now() - began;
const outcome = await newest('trial');
report(await traffic, { askedAt, madeAt, askedAgainAt, triedAt }, say);
say(`The backup made under load, restored: ${outcome}.`);
await stop();
rmSync(folder, { recursive: true });
process.exitCode = outcome === 'equal' ? process.exitCode : 1;
