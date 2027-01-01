import { soon } from '../../worker/journeys/cast.ts';
import { at, numberAt, type Owner, textAt } from '../../worker/studio.ts';
import type { Asking, Someone } from './asking.ts';
import type { Client } from './clients.ts';
import { dayOf, planClass } from './opening.ts';
import { USES } from './size.ts';

const HOUR = 3_600_000;
const GIFT = 5_000;
/** Off the price, in hundredths of a percent. */
const PART_OFF = 2_000;

/** What is sold besides the pass, and the codes that make it cheaper. */
export interface Offers {
  readonly gift_id: string;
  readonly part: string;
  readonly free: string;
}

export async function openOffers(owner: Owner): Promise<Offers> {
  const gift = await owner.post('/api/v1/products/create', {
    terms: { type: 'gift_card', choices: [GIFT], lasts: { type: 'forever' } },
    copy: { en: { name: 'Gift card' } },
    on_sale: true,
  });
  const offers = { gift_id: textAt(gift, 'product_id'), part: 'PARTOFF', free: 'ALLOFF' };
  for (const [code, bps] of [
    [offers.part, PART_OFF],
    [offers.free, 10_000],
  ]) {
    await owner.post('/api/v1/discounts/create', { plan: { code, off: { type: 'percent', bps } } });
  }
  return offers;
}

export const reduced = (price: number): number => price - (price * PART_OFF) / 10_000;

export interface Till {
  readonly owner: Someone;
  readonly studio_id: string;
  readonly product_id: string;
  readonly price: number;
  readonly offers: Offers;
  /** One of today, for who pays once they are there. */
  readonly today: string;
}

/** What one person does at the desk, what goes into the drawer, and how many visits they have more. */
interface Way {
  readonly cash: (price: number) => number;
  readonly visits: number;
  readonly pays: (asking: Asking, who: Client, till: Till) => Promise<unknown>;
}

interface Sale {
  readonly product_id: string;
  readonly amount?: number;
  readonly code?: string;
  readonly payments: readonly { readonly with: 'cash' | 'credit'; readonly amount: number }[];
}

/** Sells something. The press that takes the money is sent twice at once, and it may move only once. */
async function sells(asking: Asking, who: Client, till: Till, sale: Sale): Promise<unknown> {
  const { owner, studio_id } = till;
  const { product_id, amount, code, payments } = sale;
  const line = amount === undefined ? { product_id } : { product_id, amount };
  const discount = code === undefined ? {} : { discount: { type: 'code', code } };
  const input = { studio_id, buyer_id: who.person_id, lines: [line], ...discount };
  const path = '/api/v1/desk/sale';
  const start = { kind: 'desk: sell', who: owner, path: `${path}/start`, input };
  const order_id = at((await asking.ask(start)).answer, ['order_id']);
  const kind = 'desk: take money';
  const pay = { kind, who: owner, path: `${path}/pay`, input: { order_id, payments } };
  const press = { ...pay, key: asking.newKey() };
  const [first] = await Promise.all([asking.ask(press), asking.ask(press)]);
  return first.answer;
}

const cash = (amount: number) => [{ with: 'cash', amount } as const];

const inCash: Way = {
  cash: (price) => price,
  visits: USES,
  pays: (asking, who, till) =>
    sells(asking, who, till, { product_id: till.product_id, payments: cash(till.price) }),
};

const withCode: Way = {
  cash: reduced,
  visits: USES,
  pays: (asking, who, till) => {
    const { product_id, offers, price } = till;
    return sells(asking, who, till, {
      product_id,
      code: offers.part,
      payments: cash(reduced(price)),
    });
  },
};

const forNothing: Way = {
  cash: () => 0,
  visits: USES,
  pays: (asking, who, till) => {
    const { product_id, offers } = till;
    return sells(asking, who, till, { product_id, code: offers.free, payments: [] });
  },
};

/** They buy a card, turn it into credit, and pay a part with that. */
const withGiftCard: Way = {
  cash: (price) => price,
  visits: USES,
  pays: async (asking, who, till) => {
    const { owner, studio_id, product_id, price, offers } = till;
    const card = await sells(asking, who, till, {
      product_id: offers.gift_id,
      amount: GIFT,
      payments: cash(GIFT),
    });
    const id = String(at(card, ['lines', 0, 'gift_card', 'gift_card_id']));
    const shows = `/api/v1/gift-cards/code?gift_card_id=${id}`;
    const shown = await asking.ask({ kind: 'desk: gift card', who: owner, path: shows });
    const use = {
      kind: 'desk: gift card',
      who: owner,
      path: '/api/v1/desk/gift-card/use',
      input: { studio_id, person_id: who.person_id, code: at(shown.answer, ['code']) },
    };
    await asking.ask(use);
    const payments = [{ with: 'credit', amount: GIFT } as const, ...cash(price - GIFT)];
    return sells(asking, who, till, { product_id, payments });
  },
};

/** They book without a pass, come, and pay then. */
const onceThere: Way = {
  cash: (price) => price,
  visits: USES - 1,
  pays: async (asking, who, till) => {
    const { owner, studio_id, product_id, price, today: session_id } = till;
    const { person_id } = who;
    const booked = await asking.ask({
      kind: 'desk: pays later',
      who: owner,
      path: '/api/v1/desk/book',
      input: { studio_id, session_id, person_id, pays_at_desk: true },
    });
    const visit = { studio_id, booking_id: at(booked.answer, ['booking_id']) };
    const comes = { who: owner, path: '/api/v1/desk/check-in', input: visit };
    await asking.ask({ kind: 'desk: check in', ...comes });
    const sold = await sells(asking, who, till, { product_id, payments: cash(price) });
    const pass_id = at(sold, ['lines', 0, 'pass_id']);
    const uses = { who: owner, path: '/api/v1/desk/use-pass', input: { ...visit, pass_id } };
    return asking.ask({ kind: 'desk: pays later', ...uses });
  },
};

const WAYS: readonly Way[] = [inCash, withCode, withGiftCard, forNothing, onceThere];

/** Each comes with another way to pay than the one before. */
export const wayOf = (number: number): Way => WAYS[number % WAYS.length] ?? inCash;

/** Who cancels when it is too late for that, and loses the visit. */
export interface Leaver {
  readonly client: Client;
  readonly booking_id: string;
}

/** A class in two hours. Those who will leave it late have their places before the rush. */
export async function openToday(
  owner: Owner,
  about: { studio_id: string; service_id: string; leavers: readonly Client[]; walkIns: number },
): Promise<{ today: string; leavers: readonly Leaver[] }> {
  const { studio_id, service_id, walkIns } = about;
  const today = await planClass(owner, {
    studio_id,
    service_id,
    starts: soon(),
    // Where all press at the same moment nobody else comes, and a class has at least one place.
    places: Math.max(1, about.leavers.length + walkIns),
  });
  const leavers: Leaver[] = [];
  for (const client of about.leavers) {
    const asked = { studio_id, session_id: today, person_id: client.person_id };
    const booked = await owner.post('/api/v1/desk/book', asked);
    leavers.push({ client, booking_id: textAt(booked, 'booking_id') });
  }
  return { today, leavers };
}

/** Cancels too late. Answers what is wrong with what they were told. */
export async function leavesLate(
  asking: Asking,
  { client, booking_id }: Leaver,
  { owner, studio_id }: { owner: Someone; studio_id: string },
): Promise<string[]> {
  const { answer } = await asking.ask({
    kind: 'cancel late',
    who: client.hasBrowser ? client : owner,
    path: client.hasBrowser ? '/api/v1/bookings/cancel' : '/api/v1/desk/cancel',
    input: client.hasBrowser ? { booking_id } : { studio_id, booking_id },
  });
  const isLate = at(answer, ['state']) === 'late_cancelled';
  return isLate && at(answer, ['visit_returned']) === false
    ? []
    : [`who cancelled late was told ${JSON.stringify(answer)}`];
}

const WATCHED = [
  'receivable',
  'cash_on_hand',
  'provider_clearing',
  'client_credit',
  'gift_card_liability',
];

/** What the books have on the accounts that only sales move. */
export async function inTheBooks(owner: Owner): Promise<ReadonlyMap<string, number>> {
  const now = performance.timeOrigin + performance.now();
  // Until tomorrow, because midnight may pass between two readings.
  const days = `from=${dayOf(now)}&until=${dayOf(now + 24 * HOUR)}`;
  const standing = at(await owner.get(`/api/v1/money/statement?${days}`), ['standing']);
  const lines = Array.isArray(standing) ? standing : [];
  const all = lines.map(
    (one: unknown) => [textAt(one, 'account'), numberAt(one, 'amount')] as const,
  );
  return new Map(all);
}

/** Whether cash and cards came to just what was sold, and no credit or gift card is left over. */
export function moneyMoved(
  before: ReadonlyMap<string, number>,
  after: ReadonlyMap<string, number>,
  due: Readonly<Record<string, number>>,
): string[] {
  return WATCHED.flatMap((account) => {
    const moved = (after.get(account) ?? 0) - (before.get(account) ?? 0);
    const wanted = due[account] ?? 0;
    return moved === wanted
      ? []
      : [`the books: ${account} moved by ${String(moved)} in place of ${String(wanted)}`];
  });
}
