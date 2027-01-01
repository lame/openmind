import { setTimeout as sleep } from 'node:timers/promises';
import { at } from '../../worker/studio.ts';
import type { Answered, Asking, Someone, Wanted } from './asking.ts';
import type { Client } from './clients.ts';

/** What goes on in the studio while everyone books. */
export interface Meanwhile {
  readonly owner: Someone;
  readonly studio_id: string;
  readonly product_id: string;
  readonly price: number;
  /** People of today's classes, who come in now. */
  readonly arriving: readonly { studio_id: string; session_id: string; booking_id: string }[];
  /** Each buys one pass online, with a made-up card. */
  readonly buyers: readonly Client[];
  /** They buy one at the desk. */
  readonly walkIns: readonly Client[];
}

/** Does it again and again at a steady pace, whether or not the one before is over. */
async function every<T>(
  ms: number,
  things: readonly T[],
  does: (thing: T) => Promise<unknown>,
): Promise<void> {
  const running = things.map(async (thing, number) => {
    await sleep(number * ms);
    await does(thing);
  });
  await Promise.all(running);
}

/** Asks for nearly nothing twenty times a second. How long that takes is how long everyone stands still. */
export async function pulse(asking: Asking, isOver: () => boolean): Promise<void> {
  const beats: Promise<unknown>[] = [];
  while (!isOver()) {
    beats.push(asking.ask({ kind: 'pulse', who: null, path: '/api/v1/studios' }));
    await sleep(50);
  }
  await Promise.all(beats);
}

/** The list of a class and a check-in, each second. */
export const checkIns = (asking: Asking, { owner, arriving }: Meanwhile): Promise<void> =>
  every(1_000, arriving, async ({ studio_id, session_id, booking_id }) => {
    const roster = `/api/v1/desk/roster?studio_id=${studio_id}&session_id=${session_id}`;
    await asking.ask({ kind: 'desk: list', who: owner, path: roster });
    const input = { studio_id, booking_id };
    await asking.ask({ kind: 'desk: check in', who: owner, path: '/api/v1/desk/check-in', input });
  });

/** An impatient press, sent twice at once as one. The money may move only once. */
async function twice(asking: Asking, wanted: Wanted): Promise<Answered> {
  const one = { ...wanted, key: asking.newKey() };
  const [first] = await Promise.all([asking.ask(one), asking.ask(one)]);
  return first;
}

/** A pass sold for cash, every two seconds. */
export const cashSales = (asking: Asking, about: Meanwhile): Promise<void> =>
  every(2_000, about.walkIns, async ({ person_id }) => {
    const { owner: who, studio_id, product_id, price } = about;
    const sale = '/api/v1/desk/sale';
    const lines = [{ product_id }];
    const input = { studio_id, buyer_id: person_id, lines };
    const begun = await asking.ask({ kind: 'desk: sell', who, path: `${sale}/start`, input });
    const order_id = at(begun.answer, ['order_id']);
    const payments = [{ with: 'cash', amount: price }];
    const paid = { order_id, payments };
    await twice(asking, { kind: 'desk: take cash', who, path: `${sale}/pay`, input: paid });
  });

/**
 * A pass bought online, every two seconds. The card is made up, and its provider is a part of the
 * try-out studio. So nobody waits for a real one here, and its work is done by the studio's own object.
 */
export const cardSales = (asking: Asking, about: Meanwhile): Promise<void> =>
  every(2_000, about.buyers, (who) => buys(asking, who, about));

async function buys(asking: Asking, who: Client, about: Meanwhile): Promise<void> {
  const { studio_id, product_id } = about;
  const input = { studio_id, lines: [{ product_id }] };
  const start = { kind: 'online: start to pay', who, path: '/api/v1/checkout/start', input };
  const order_id = at((await twice(asking, start)).answer, ['order', 'order_id']);
  if (typeof order_id !== 'string') {
    return;
  }
  const path = `/api/v1/checkout/card-form?order_id=${order_id}`;
  for (let tries = 0; tries < 100; tries += 1) {
    const form = await asking.ask({ kind: 'online: card form', who, path });
    const secret = at(form.answer, ['client_secret']);
    if (typeof secret === 'string') {
      const typed = { secret, card: 'good' };
      const card = { kind: 'online: card', who, path: '/api/try-out/card', input: typed };
      await Promise.all([asking.ask(card), asking.ask(card)]);
      const check = { who, path: '/api/v1/checkout/check', input: { order_id } };
      await Promise.all([
        asking.ask({ kind: 'online: pay', ...check }),
        asking.ask({ kind: 'online: pay', ...check }),
      ]);
      return;
    }
    await sleep(300);
  }
}

/** A manager opens the three long reports about a year, one after the other. */
export async function reports(asking: Asking, who: Someone, year: { from: string; until: string }) {
  for (const name of ['attendance', 'retention', 'sales']) {
    const path = `/api/v1/reports/${name}?from=${year.from}&until=${year.until}`;
    await asking.ask({ kind: `report: ${name}`, who, path });
  }
}

const BACKUPS = '/api/v1/upkeep/backups';

/** Asks for a backup, and waits until it is there. Answers what became of it, and its size. */
export async function backup(asking: Asking, who: Someone): Promise<string> {
  const newest = async () => {
    const { answer } = await asking.ask({ kind: 'look at backups', who, path: BACKUPS });
    const [id, state] = [at(answer, ['items', 0, 'backup_id']), at(answer, ['items', 0, 'state'])];
    const bytes = at(answer, ['items', 0, 'size_bytes']);
    return { id, state, bytes, isFailing: at(answer, ['is_failing']) === true };
  };
  const before = await newest();
  await asking.ask({ kind: 'ask for a backup', who, path: `${BACKUPS}/make`, input: {} });
  for (let tries = 0; tries < 120; tries += 1) {
    await sleep(1_000);
    const now = await newest();
    // A try before this one may have failed too.
    if ((now.isFailing && !before.isFailing) || (now.id !== before.id && now.state === 'failed')) {
      return 'it failed';
    }
    if (now.id !== before.id && now.state !== 'copying') {
      return `${String(now.state)}, ${(Number(now.bytes) / 1e6).toFixed(1)} MB packed`;
    }
  }
  return 'it was not there after two minutes';
}
