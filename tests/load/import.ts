// The large import of docs/design/12-build-plan.md, M4: a studio with 100,000 clients and 2 million
// past visits moves in, while the other studios of the company work. By hand, with a release build:
// npm run load:import -- 100000 2000000
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { at, numberAt, openStudio, textAt } from '../worker/studio.ts';
import { databases, instance, send, start } from './instance.ts';
import { judge, line, table } from './report.ts';
import { addNewcomer, isStudio, name, NEW_STUDIO, seed } from './seed.ts';
import { run } from './traffic.ts';

const RATE = 100;
const LONGEST_SECONDS = 3 * 3_600;
const people = Number(process.argv[2] ?? '100000');
const visits = Number(process.argv[3] ?? '2000000');
const folder = mkdtempSync(join(tmpdir(), 'openmind-load-'));
const now = Math.floor(performance.timeOrigin + performance.now());
const today = new Date(now).toISOString().slice(0, 10);
const say = (text: string) => process.stdout.write(`${text}\n`);

let stop = await start(folder);
const owner = await openStudio(instance);
const color = '#336699';
const tag = textAt(await owner.post('/api/v1/tags/create', { name: 'Regulars', color }), 'tag_id');
await stop();
const file = databases(folder).find(isStudio);
if (file === undefined) {
  throw new Error('no database was found');
}
seed(file, now);
addNewcomer(file, now);
const megabytes = () => String(Math.round(statSync(file).size / 1e6));
say(`The database has ${megabytes()} MB.`);
stop = await start(folder);

const merchant = 'merchant_id=mer_00000000000000000000001000';
const look = () => owner.get(`/api/v1/imports/one?${merchant}`);
const started = await owner.post('/api/v1/imports/start', {
  studio_id: NEW_STUDIO,
  source: 'mindbody',
});
const import_id = textAt(started, 'import_id');

function* clients(): Generator<string> {
  yield 'Client ID,First Name,Last Name,Email,Mobile Phone\n';
  for (let number = 0; number < people; number += 1) {
    const [given, last] = [name(number * 3), name(number * 5)];
    const email = `${given}.${last}.${String(number)}@example.org`.toLowerCase();
    yield `${String(number)},${given},${last},${email},\n`;
  }
}

function* past(): Generator<string> {
  yield 'Client ID,Class Name,Visit Date,Staff,Visit Status,Booking ID\n';
  for (let number = 0; number < visits; number += 1) {
    const day = new Date(now - (1 + (number % 1_000)) * 86_400_000).toISOString().slice(0, 10);
    const [year = '', month = '', date = ''] = day.split('-');
    const client = String((number * 7) % people);
    yield `${client},Morning flow,${month}/${date}/${year},Bo Lee,Attended,${String(number)}\n`;
  }
}

/** All letters are plain ones, so a letter is a byte. */
async function hand(title: string, part: string, rows: Iterable<string>): Promise<void> {
  const text = [...rows].join('');
  const about = { import_id, name: `${title}.csv`, bytes: text.length };
  const place = await owner.post('/api/v1/imports/files/start', about);
  const file_id = textAt(place, 'file_id');
  const size = numberAt(place, 'part_bytes');
  for (let number = 0; number < numberAt(place, 'parts'); number += 1) {
    const { status } = await send(
      `/api/v1/imports/files/part?file_id=${file_id}&number=${String(number)}`,
      {
        method: 'POST',
        headers: { cookie: owner.cookie(), Origin: owner.origin },
        body: text.slice(number * size, (number + 1) * size),
      },
    );
    if (status !== 200) {
      throw new Error(`part ${String(number)} of ${title} was answered with ${String(status)}`);
    }
  }
  const number = title === 'clients' ? 0 : 1;
  const columns = at(await look(), ['import', 'files', number, 'fits', part]);
  const writing = { days: 'month_first', decimals: 'point', country_code: '1' };
  await owner.post('/api/v1/imports/files/set', { file_id, layout: { part, columns, writing } });
}
await hand('clients', 'people', clients());
await hand('visits', 'past_visits', past());

let isOver = false;
const began = performance.now();
const since = () => performance.now() - began;
const traffic = run(owner, {
  rate: RATE,
  seconds: LONGEST_SECONDS,
  today,
  tag,
  books: true,
  isOver: () => isOver,
});

/** Lets the import do a piece of work, and answers when that was over. */
async function does(work: string): Promise<number> {
  await owner.post('/api/v1/imports/run', { import_id, work });
  for (;;) {
    await sleep(1_000);
    const view = await look();
    const fault = at(view, ['import', 'fault']);
    if (fault !== null) {
      throw new Error(JSON.stringify(fault));
    }
    if (at(view, ['import', 'busy']) === null) {
      say(`${work}: ${JSON.stringify(at(view, ['import', 'counts']))}`);
      return since();
    }
  }
}

await sleep(10_000);
const readFrom = since();
const readUntil = await does('read');
const appliedUntil = await does('apply');
await sleep(10_000);
isOver = true;
const took = await traffic;
await stop();

table(took, say);
const between = (from: number, to: number) => took.filter((one) => one.at >= from && one.at < to);
say(line('while it reads', between(readFrom, readUntil)));
say(line('while it applies', between(readUntil, appliedUntil)));
say(line('no import', [...between(0, readFrom), ...between(appliedUntil, Infinity)]));
const minutes = (ms: number) => (ms / 60_000).toFixed(1);
say(
  `Read in ${minutes(readUntil - readFrom)} minutes, applied in ${minutes(appliedUntil - readUntil)}.`,
);
say(`The database has ${megabytes()} MB.`);
judge(took, say);
rmSync(folder, { recursive: true });
