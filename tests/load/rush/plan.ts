import { setTimeout as sleep } from 'node:timers/promises';
import { type Owner, textAt } from '../../worker/studio.ts';
import { chance } from '../traffic.ts';
import { Asking, type Someone } from './asking.ts';
import { charges, classes, paid, visits, visitsLeft } from './check.ts';
import { arrival, type Classes, type Client, comes, type Told } from './clients.ts';
import {
  backup,
  cardSales,
  checkIns,
  deskSales,
  hasCode,
  leaving,
  type Meanwhile,
  pulse,
  reports,
} from './meanwhile.ts';
import { dayOf, type Model, planClass } from './opening.ts';
import type { Outcome } from './report.ts';
import { PLACES, USES } from './size.ts';
import { inTheBooks, moneyMoved, type Offers, openToday, reduced, wayOf } from './ways.ts';

const DAY = 86_400_000;

export interface Rush {
  readonly name: string;
  readonly people: number;
  /** In which everyone comes. 0 is the same moment, for one single class. */
  readonly withinMs: number;
  readonly wantedClasses: number;
  readonly withReports?: boolean;
  readonly withBackup?: boolean;
}

/** What a run has to draw from. Nobody comes to two rushes. */
export class Crowd {
  readonly #clients: readonly Client[];
  readonly #arriving: Meanwhile['arriving'];
  #used = 0;
  #arrived = 0;

  constructor(clients: readonly Client[], arriving: Meanwhile['arriving']) {
    this.#clients = clients;
    this.#arriving = arriving;
  }

  next(count: number): readonly Client[] {
    const these = this.#clients.slice(this.#used, this.#used + count);
    if (these.length < count) {
      throw new Error('there are not enough people for all of these rushes');
    }
    this.#used += count;
    return these;
  }

  arriving(count: number): Meanwhile['arriving'] {
    const these = this.#arriving.slice(this.#arrived, this.#arrived + count);
    this.#arrived += count;
    return these;
  }
}

export interface Place {
  readonly owner: Owner;
  readonly model: Model;
  readonly offers: Offers;
  readonly crowd: Crowd;
  readonly now: number;
  /** True where Cloudflare says from where each request comes. */
  readonly isElsewhere: boolean;
}

/** Plays one rush, and looks afterwards whether everything is right. */
export async function play(rush: Rush, place: Place): Promise<Outcome> {
  const { owner, model, offers, crowd, now } = place;
  const { studio_id, service_id, product_id, price } = model;
  const session_ids = await wantedClasses(rush, place);
  const seconds = Math.floor(rush.withinMs / 1_000);
  const clients = crowd.next(rush.people);
  const walkIns = crowd.next(Math.floor(seconds / 2));
  const late = crowd.next(Math.floor(seconds / 2));
  // Who can't sign in here can't pay online either.
  const buyers = crowd.next(Math.floor(seconds / 2)).filter(({ hasBrowser }) => hasBrowser);
  if (rush.withBackup === true) {
    await proves(owner);
  }
  const desk: Someone = { cookie: owner.cookie(), ip: place.isElsewhere ? null : '192.0.2.1' };
  const arriving = crowd.arriving(seconds);
  const checks = new Asking(owner.origin, `check ${rush.name} ${String(rush.people)}`);
  const everyone = [...clients, ...buyers, ...walkIns, ...late];
  const before = await visitsLeft(checks, desk, everyone);
  const paidBefore = await paid(checks, buyers);
  const booksBefore = await inTheBooks(owner);
  const about = { studio_id, service_id, leavers: late, walkIns: walkIns.length };
  const { today, leavers } = await openToday(owner, about);
  const till = { owner: desk, studio_id, product_id, price, offers, today };
  const meanwhile = {
    owner: desk,
    studio_id,
    product_id,
    arriving,
    buyers,
    walkIns,
    leavers,
    till,
  };

  const asking = new Asking(owner.origin, `${rush.name} ${String(rush.people)}`);
  const week = { studio_id, session_ids, from: dayOf(now + 7 * DAY), to: dayOf(now + 13 * DAY) };
  const { told, notes, untrue } = await all(asking, rush, { clients, week, meanwhile, now });
  // Two seconds later the jobs have given away what was free.
  await sleep(2_000);

  const found = await classes(checks, desk, { studio_id, session_ids, told });
  const due = new Map(everyone.map(({ person_id }) => [person_id, 0]));
  const add = (person_id: string, visits: number) =>
    due.set(person_id, (due.get(person_id) ?? 0) + visits);
  const sold = whatIsDue({ buyers, walkIns, late }, price);
  for (const [person_id, visits] of sold.visits) {
    add(person_id, visits);
  }
  for (const person_id of found.holders) {
    add(person_id, -1);
  }
  const wrongs = [
    ...found.wrongs,
    ...visits(before, await visitsLeft(checks, desk, everyone), due),
    ...charges(paidBefore, await paid(checks, buyers), sold.byCard),
    ...moneyMoved(booksBefore, await inTheBooks(owner), sold.books),
    ...untrue,
  ];
  const { name, people } = rush;
  const outcome = { name, people, buyers: buyers.length, notes };
  return { ...outcome, waited: asking.waited, found: { ...found, wrongs } };
}

interface Due {
  readonly visits: ReadonlyMap<string, number>;
  readonly byCard: ReadonlyMap<string, number>;
  readonly books: Readonly<Record<string, number>>;
}

/** What the sales and the late cancels have to come to. */
function whatIsDue(
  who: Readonly<Record<'buyers' | 'walkIns' | 'late', readonly Client[]>>,
  price: number,
): Due {
  const online = who.buyers.map(
    ({ person_id }, number) => [person_id, hasCode(number) ? reduced(price) : price] as const,
  );
  const sum = (amounts: readonly number[]) => amounts.reduce((all, one) => all + one, 0);
  return {
    visits: new Map([
      ...who.buyers.map(({ person_id }) => [person_id, USES] as const),
      ...who.walkIns.map(({ person_id }, number) => [person_id, wayOf(number).visits] as const),
      ...who.late.map(({ person_id }) => [person_id, -1] as const),
    ]),
    byCard: new Map(online),
    books: {
      provider_clearing: sum(online.map(([, amount]) => amount)),
      cash_on_hand: sum(who.walkIns.map((_, number) => wayOf(number).cash(price))),
    },
  };
}

/** The owner shows again who they are, because a backup asks for a proof of the last ten minutes. */
async function proves(owner: Owner): Promise<void> {
  // Each code of the authenticator works once, and there is a new one every 30 seconds.
  await sleep(30_000);
  const begun = await owner.post('/api/v1/auth/second-step/start', {});
  await owner.post('/api/v1/auth/second-step/finish', {
    challenge_id: textAt(begun, 'challenge_id'),
    proof: { type: 'authenticator', code: owner.nextCode() },
    client: 'web',
  });
}

/** New ones for each rush, in the week after next. */
async function wantedClasses(rush: Rush, { owner, model, now }: Place): Promise<string[]> {
  const { studio_id, service_id } = model;
  const session_ids: string[] = [];
  for (let one = 0; one < rush.wantedClasses; one += 1) {
    const starts = now + 9 * DAY + one * 1_800_000;
    session_ids.push(await planClass(owner, { studio_id, service_id, starts, places: PLACES }));
  }
  return session_ids;
}

interface Scene {
  readonly clients: readonly Client[];
  readonly week: Classes;
  readonly meanwhile: Meanwhile;
  readonly now: number;
}

/** Everything that happens at once. */
async function all(
  asking: Asking,
  rush: Rush,
  { clients, week, meanwhile, now }: Scene,
): Promise<{ told: readonly Told[]; notes: readonly string[]; untrue: readonly string[] }> {
  const below = chance(7);
  const isReady = rush.withinMs === 0;
  let isOver = false;
  const beats = pulse(asking, () => isOver);
  const other = beside(asking, rush, { meanwhile, now });
  const told = await Promise.all(
    clients.map((client) =>
      comes(asking, client, week, { below, after: arrival(below, rush.withinMs), isReady }),
    ),
  );
  const { notes, untrue } = await other;
  isOver = true;
  await beats;
  return { told: told.flat(), notes, untrue };
}

async function beside(
  asking: Asking,
  rush: Rush,
  { meanwhile, now }: { meanwhile: Meanwhile; now: number },
): Promise<{ notes: readonly string[]; untrue: readonly string[] }> {
  const long = async (): Promise<readonly string[]> => {
    await sleep(rush.withinMs / 12);
    const year = { from: dayOf(now - 365 * DAY), until: dayOf(now - DAY) };
    const [, made] = await Promise.all([
      rush.withReports === true ? reports(asking, meanwhile.owner, year) : undefined,
      rush.withBackup === true ? backup(asking, meanwhile.owner) : undefined,
    ]);
    return made === undefined ? [] : [`The backup: ${made}.`];
  };
  const [notes, untrue] = await Promise.all([
    long(),
    leaving(asking, meanwhile),
    checkIns(asking, meanwhile),
    deskSales(asking, meanwhile),
    cardSales(asking, meanwhile),
  ]);
  return { notes, untrue };
}
