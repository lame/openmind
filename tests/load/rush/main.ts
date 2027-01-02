// A large studio's busiest day: booking opens, and hundreds want the same few classes while the desk
// works, passes are sold, a manager reads long reports and a backup is made. With a release build:
// cd crates/api && worker-build --release && cd ../.. && npm run load:rush
// What it found: docs/design/30-busiest-day.md.
import { mkdtempSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { setTimeout } from 'node:timers/promises';
import { parseArgs } from 'node:util';
import { at, type Owner, type Reachable } from '../../worker/studio.ts';
import { Budget } from '../budget.ts';
import { databases, instance, keepWithin, send, sendTo, start } from '../instance.ts';
import { isStudio } from '../seed.ts';
import type { Client } from './clients.ts';
import { fill } from './fill.ts';
import { person, secretOf } from './ids.ts';
import { addClient, type Model, openModel, sellPass } from './opening.ts';
import { Crowd, type Place, play, type Rush } from './plan.ts';
import { judge, type Outcome, summary, tell } from './report.ts';
import { openOffers } from './ways.ts';
import { signsIn, whoSignsIn } from './signing.ts';
import { LARGE_COMPANY, LARGE_STUDIO, TEACHERS, WANTED_CLASSES } from './size.ts';

const { values } = parseArgs({
  options: {
    company: { type: 'boolean', default: false },
    people: { type: 'string', default: '200,600,1200,1500,2400' },
    usual: { type: 'string', default: '600' },
    seconds: { type: 'string', default: '60' },
    // The address of an empty try-out studio. Its set-up code comes from the variable SETUP_CODE.
    at: { type: 'string', default: '' },
    // Somebody pays for what runs elsewhere, so the test ends at once when it has asked this much.
    requests: { type: 'string' },
    minutes: { type: 'string' },
    only: { type: 'string', default: '' },
    // How long the studio has been open. 0 is two years.
    days: { type: 'string', default: '0' },
  },
});
if (values.at === '' && (values.requests ?? values.minutes) !== undefined) {
  throw new Error('--requests and --minutes are only for --at: nobody pays for a run here');
}
const say = (text: string): void => void process.stdout.write(`${text}\n`);
const now = Math.floor(performance.timeOrigin + performance.now());

const withinMs = Number(values.seconds) * 1_000;
const usual = { people: Number(values.usual), withinMs, wantedClasses: WANTED_CLASSES };
const oneClass = { withinMs: 0, wantedClasses: 1 };
const rushes: readonly Rush[] = [
  ...[50, 200, 1_000].map((people) => ({ name: 'one class at once', people, ...oneClass })),
  ...values.people.split(',').map((people) => ({
    ...usual,
    name: 'booking opens',
    people: Number(people),
  })),
  { ...usual, name: 'and long reports', withReports: true },
  { ...usual, name: 'and a backup', withBackup: true },
  { ...usual, name: 'and both', withReports: true, withBackup: true },
].filter(({ name }) => name.includes(values.only));
if (rushes.length === 0) {
  throw new Error(`no rush has "${values.only}" in its name`);
}

/** Who books, who buys online or at the desk, and who leaves a class of today, in all rushes. Nobody comes to two. */
const needed = rushes
  .map(({ people, withinMs: ms }) => people + 3 * Math.floor(ms / 2_000))
  .reduce((sum, count) => sum + count, 0);

/** Elsewhere only a few sign in, and the desk books for the others. */
const signed = whoSignsIn(rushes);

/**
 * About how often all of this asks elsewhere: three times to enter each person with a pass, five for each who
 * books with the looks before and after, and 24 times a second as long as people come. Counted once,
 * before people also cancelled late and paid in several ways: 2,995 for 200 people.
 */
const expected = rushes
  .map(({ people, withinMs: ms }) => 5 * people + 24 * Math.ceil(ms / 1_000) + 200)
  .reduce((sum, count) => sum + count, 3 * needed + 20 * signed.size);

interface Ready extends Omit<Place, 'offers'> {
  /** Ends it. Answers what the made-up provider of cards has taken, where that can be seen. */
  readonly close: () => Promise<readonly number[] | null>;
}

/** Here, with the whole past of a large studio. */
async function here(): Promise<Ready> {
  const usually = values.company ? LARGE_COMPANY : LARGE_STUDIO;
  const days = Number(values.days) || usually.days;
  // Everyone who ever came is on file, so there are fewer of them after a shorter time.
  const active = needed + TEACHERS;
  const people = Math.max(active, Math.round((usually.people * days) / usually.days));
  const size = { ...usually, days, active, people };
  const folder = mkdtempSync(join(tmpdir(), 'openmind-rush-'));
  const stopEmpty = await start(folder, { TRY_OUT: 'yes' });
  const { owner, model } = await openModel(instance, now);
  await stopEmpty();
  const file = databases(folder).find(isStudio);
  if (file === undefined) {
    throw new Error('no database was found');
  }
  const { today, bookings } = fill(file, size, model, now);
  const space = () => `The database has ${String(Math.round(statSync(file).size / 1e6))} MB.`;
  const facts = [size.studios, 'studios,', size.people, 'people,', bookings, 'bookings.'];
  say(`${facts.join(' ')} ${space()}`);
  // The copy of the small studio from before could be full already. The large one begins anew.
  for (const old of databases(folder).filter((name) => name.includes('ReportsCopy'))) {
    for (const end of ['', '-wal', '-shm']) {
      rmSync(`${old}${end}`, { force: true });
    }
  }
  const clients = Array.from({ length: size.active }, (_, number): Client => {
    const ip = `10.${String(number >> 16)}.${String((number >> 8) & 255)}.${String(number & 255)}`;
    const cookie = `__Host-openmind=${secretOf(number)}`;
    return { person_id: person(number), cookie, ip, hasBrowser: true };
  });
  const stop = await start(folder, { TRY_OUT: 'yes' });
  say(`The copy for reports was full after ${String(await copyIsFull(folder))} seconds.`);
  const close = async () => {
    await stop();
    say(space());
    const charges = chargesIn(file);
    rmSync(folder, { recursive: true });
    return charges;
  };
  // The first ones teach.
  const crowd = new Crowd(clients.slice(TEACHERS), today);
  return { owner, model, crowd, now, isElsewhere: false, close };
}

/** Waits until reports are answered by their copy. */
async function copyIsFull(folder: string): Promise<number> {
  const began = performance.now();
  const seconds = () => Math.round((performance.now() - began) / 1_000);
  await send('/api/v1/session');
  while (seconds() < 1_200) {
    const files = databases(folder).filter((name) => name.includes('ReportsCopy'));
    if (files.some(isFull)) {
      return seconds();
    }
    await setTimeout(500);
  }
  throw new Error('the copy for reports did not become full');
}

function isFull(file: string): boolean {
  const db = new DatabaseSync(file, { readOnly: true });
  const has = db.prepare("SELECT 1 FROM sqlite_schema WHERE name = '_copy'").get() !== undefined;
  const stands = has ? db.prepare('SELECT filling_json FROM _copy').get() : undefined;
  db.close();
  return stands?.['filling_json'] === null;
}

/** What the made-up provider of cards took, in cents. It keeps its own list, apart from our books. */
function chargesIn(file: string): readonly number[] {
  const db = new DatabaseSync(file, { readOnly: true });
  const known: unknown = JSON.parse(
    String(db.prepare('SELECT known_json FROM try_out_cards').get()?.['known_json'] ?? '{}'),
  );
  db.close();
  const sales = at(known, ['sales']);
  return (Array.isArray(sales) ? sales : [])
    .filter((sale) => at(sale, ['status']) === 'Paid')
    .map((sale) => Number(at(sale, ['amount'])));
}

/** Enters everyone who comes, one after the other, each with a pass. */
async function enters(server: Reachable, owner: Owner, model: Model): Promise<readonly Client[]> {
  const { studio_id, product_id } = model;
  const clients: Client[] = [];
  for (let number = 1; number <= needed; number += 1) {
    const person_id = await addClient(owner, number);
    await sellPass(owner, { studio_id, product_id, person_id });
    if (signed.has(number - 1)) {
      const cookie = await signsIn(server, number);
      clients.push({ person_id, cookie, ip: null, hasBrowser: true });
      continue;
    }
    // The owner's browser gets another one when they show again who they are.
    clients.push({
      person_id,
      get cookie() {
        return owner.cookie();
      },
      ip: null,
      hasBrowser: false,
    });
  }
  if (signed.size > 0) {
    // The last sign-ins no longer count for the limit of this network then.
    await setTimeout(60_000);
  }
  return clients;
}

/**
 * At an empty try-out studio that runs somewhere else, such as at Cloudflare. A few clients sign in
 * there, book for themselves and pay online. For the others the desk books: the same decision, by another
 * door.
 */
async function elsewhere(address: string): Promise<Ready> {
  const { origin } = new URL(address);
  const most = {
    requests: Number(values.requests ?? '60000'),
    minutes: Number(values.minutes ?? '30'),
  };
  say(`This asks about ${String(expected)} times, one after the other until everyone is entered.`);
  if (expected > most.requests) {
    throw new Error(
      `that is more than the ${String(most.requests)} that are allowed. Choose fewer with --people and --only, or allow more with --requests. Nothing was asked`,
    );
  }
  const budget = new Budget(
    most,
    () => performance.now(),
    (why) => {
      say(`STOPPED: ${why}. Nothing more is asked. What was still running has no result.`);
      process.exit(2);
    },
  );
  budget.watch();
  keepWithin(budget);
  // Only a try-out studio answers this, also while it is still empty.
  const { status } = await sendTo(origin, '/api/try-out/mail?to=nobody@example.com');
  if (status !== 200) {
    throw new Error(`${origin} is not a try-out studio. Nothing else may ever get this load.`);
  }
  const server: Reachable = {
    listen: () => Promise.resolve({ url: new URL(origin) }),
    fetch: (path, asked) => sendTo(origin, path, asked),
  };
  const code = process.env['SETUP_CODE'];
  if (code === undefined) {
    throw new Error('SETUP_CODE is missing: the set-up code of that try-out studio');
  }
  const { owner, model } = await openModel(server, now, code);
  const clients = await enters(server, owner, model);
  const close = () => {
    say(`It asked ${String(budget.asked)} times.`);
    return Promise.resolve(null);
  };
  return { owner, model, crowd: new Crowd(clients, []), now, isElsewhere: true, close };
}

const { close, ...place } = await (values.at === '' ? here() : elsewhere(values.at));
const offers = await openOffers(place.owner);
const outcomes: Outcome[] = [];
for (const rush of rushes) {
  const outcome = await play(rush, { ...place, offers });
  tell(outcome, say);
  outcomes.push(outcome);
}
const charges = await close();
summary(outcomes, say);
judge(outcomes, charges, say);
