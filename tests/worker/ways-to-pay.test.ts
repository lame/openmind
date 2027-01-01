import { afterAll, beforeAll, expect, it } from 'vitest';
import { boxPay } from './journeys/buying.ts';
import {
  aFutureDay,
  type Cast,
  classOn,
  dayPlus,
  listAt,
  localDay,
  localTime,
  makeCast,
  makeClient,
  makeService,
  type Person,
  soon,
  withQuery,
} from './journeys/cast.ts';
import { serve } from './server.ts';
import { at, numberAt, textAt } from './studio.ts';

// Ways to pay, with what becomes of it when someone cancels early, late, or gets money back.
// After each step the books have to have moved by exactly that much. The studio is new, so no other
// journey writes in its books.
const server = serve('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
const FEES = { late_cancel: 1_000, no_show: 1_500 };
const ALWAYS = { starts: 'purchase', lasts: { type: 'forever' } };

interface Shop {
  readonly single: string;
  readonly gift: string;
  readonly member: string;
  /** Begins in two hours, so a cancel of it is late. */
  readonly today: string;
  readonly later: string;
}

let cast: Cast;
let shop: Shop;
/** When the test began. What was earned counts from here, also when midnight passes. */
let firstDay: string;

async function product(name: string, terms: object, price: number | null): Promise<string> {
  const made = await cast.owner.post('/api/v1/products/create', {
    terms,
    copy: { en: { name } },
    on_sale: true,
    coverage: price === null ? [] : [{}],
    price,
  });
  return textAt(made, 'product_id');
}

function rulesOf(answer: unknown): object {
  const rules = at(answer, ['rules']);
  if (!(rules instanceof Object)) throw new Error('there are no rules');
  return rules;
}

async function setRules(rules: object): Promise<void> {
  const { owner, studio_id } = cast;
  const now = await owner.get('/api/v1/studios/booking-rules', { studio_id });
  await owner.post('/api/v1/studios/booking-rules/set', {
    studio_id,
    version: numberAt(now, 'version'),
    rules: { ...rulesOf(now), ...rules },
  });
}

const costsAFee = {
  late_cancel: 'fee',
  late_fee: FEES.late_cancel,
  no_show: 'fee',
  no_show_fee: FEES.no_show,
};

async function openShop(): Promise<Shop> {
  const { owner, studio_id } = cast;
  for (const [code, bps, most_each] of [
    ['SPRING20', 2_000, null],
    ['FREEONE', 10_000, 1],
  ]) {
    const plan = { code, off: { type: 'percent', bps }, most_each };
    await owner.post('/api/v1/discounts/create', { plan });
  }
  const single = await product('Single visit', { type: 'drop_in', valid: ALWAYS }, 2_500);
  await owner.post('/api/v1/prices/set', {
    product_id: single,
    amount: 0,
    audience: { type: 'new_clients' },
    label: 'First visit',
  });
  const terms = { type: 'gift_card', choices: [5_000], lasts: { type: 'forever' } };
  const monthly = {
    type: 'membership',
    every: { type: 'months', count: 1 },
    uses: { type: 'unlimited' },
    sign_up_fee: 0,
    freeze: { type: 'never' },
  };
  const service_id = await makeService(owner, { name: 'Evening flow' });
  const starts = soon();
  const where = { studio_id, service_id, capacity: 8 };
  return {
    single,
    gift: await product('Gift card', terms, null),
    member: await product('All classes', monthly, 12_000),
    today: await classOn(owner, { ...where, day: localDay(starts), time: localTime(starts) }),
    later: await classOn(owner, { ...where, day: aFutureDay(), time: '09:30' }),
  };
}

type Books = Readonly<Record<string, number>>;

async function books(): Promise<Books> {
  const days = { from: firstDay, until: dayPlus(firstDay, 2) };
  const path = withQuery('/api/v1/money/statement', days);
  const told = await cast.owner.get(path);
  const lines = [...listAt(told, 'standing'), ...listAt(told, 'earned')];
  return Object.fromEntries(lines.map((one) => [textAt(one, 'account'), numberAt(one, 'amount')]));
}

/** Does it, and says by how much each account moved. */
async function moves<T>(does: () => Promise<T>, by: Books): Promise<T> {
  const before = await books();
  const done = await does();
  const after = await books();
  const names = new Set([...Object.keys(before), ...Object.keys(after)]);
  const moved = [...names].map((name) => [name, (after[name] ?? 0) - (before[name] ?? 0)] as const);
  expect(Object.fromEntries(moved.filter(([, amount]) => amount !== 0))).toEqual(by);
  return done;
}

async function client(given_name: string): Promise<Person> {
  const person = await cast.client(`${given_name.toLowerCase()}@example.com`);
  await person.post('/api/v1/me/update', { given_name, family_name: 'Client' });
  return person;
}

type Payment = readonly [way: 'cash' | 'credit' | 'check' | 'external', amount: number];

async function sell(
  buyer_id: string,
  line: object,
  payments: readonly Payment[],
  code?: string,
): Promise<unknown> {
  const { owner, studio_id } = cast;
  const asked = { studio_id, buyer_id, lines: [line] };
  const discount = { type: 'code', code };
  const begun = await owner.post(
    '/api/v1/desk/sale/start',
    code === undefined ? asked : { ...asked, discount },
  );
  const paid = await owner.post('/api/v1/desk/sale/pay', {
    order_id: textAt(begun, 'order_id'),
    payments: payments.map(([way, amount]) => ({ with: way, amount })),
  });
  expect(at(paid, ['state'])).toBe('paid');
  return paid;
}

async function visits(person: Person): Promise<unknown[]> {
  const passes = await person.get('/api/v1/me/passes');
  return listAt(passes, 'items').map((one) => at(one, ['left']));
}

async function takes(person: Person, session_id: string): Promise<string> {
  const asked = { session_id, agrees_to_fees: FEES };
  const made = await person.post('/api/v1/bookings/create', asked);
  expect(at(made, ['state'])).toBe('booked');
  return textAt(made, 'booking_id');
}

const cancels = (person: Person, booking_id: string): Promise<unknown> =>
  person.post('/api/v1/bookings/cancel', { booking_id });

interface Back {
  readonly way: string;
  readonly amount: number;
  readonly to: 'cash' | 'credit' | 'original';
}

async function refundOf(order: unknown, { way, amount, to }: Back): Promise<object> {
  await cast.owner.strong();
  const payment = listAt(order, 'payments').find((one) => at(one, ['with']) === way);
  return {
    order_id: textAt(order, 'order_id'),
    order_line_id: textAt(order, 'lines', 0, 'order_line_id'),
    payment_id: textAt(payment, 'payment_id'),
    amount,
    back_to: to,
    after: 'keeps',
    reason: 'They asked for it',
  };
}

const REFUND = '/api/v1/money/refund';

async function onSite(person: Person): Promise<ReturnType<Cast['site']>> {
  return cast.site(await cast.siteSignIn(person.email, person.ip), person.ip);
}

beforeAll(async () => {
  firstDay = localDay();
  cast = await makeCast(server);
  shop = await openShop();
}, 30_000);

afterAll(() => server.close());

it('A gift card and a discount pay for a pack, and come back as what they were', async () => {
  const { owner } = cast;
  const gus = await client('Gus');
  const giver = await makeClient(owner, 'Gila', 'gila@example.com');
  const card = await moves(
    () => sell(giver, { product_id: shop.gift, amount: 5_000 }, [['cash', 5_000]]),
    { cash_on_hand: 5_000, gift_card_liability: 5_000 },
  );
  const gift_card_id = textAt(card, 'lines', 0, 'gift_card', 'gift_card_id');
  const code = textAt(await owner.get('/api/v1/gift-cards/code', { gift_card_id }), 'code');
  await moves(() => gus.post('/api/v1/gift-cards/use', { code }), {
    gift_card_liability: -5_000,
    client_credit: 5_000,
  });
  expect(await gus.refused('/api/v1/gift-cards/use', { code })).toBe('gift_card_over');
  const pack = await moves(
    () =>
      sell(
        gus.person_id,
        { product_id: cast.product_id },
        [
          ['credit', 5_000],
          ['cash', 7_000],
        ],
        'SPRING20',
      ),
    { cash_on_hand: 7_000, client_credit: -5_000, deferred_revenue: 12_000 },
  );
  expect(numberAt(pack, 'discount')).toBe(3_000);
  // What a gift card paid never becomes cash, because staff can give credit for nothing.
  const asCash = await refundOf(pack, { way: 'credit', amount: 1_000, to: 'cash' });
  expect(await owner.refused(REFUND, asCash)).toBe('wrong_fields');
  const tooMuch = await refundOf(pack, { way: 'cash', amount: 7_001, to: 'cash' });
  expect(await owner.refused(REFUND, tooMuch)).toBe('wrong_fields');
  const asCredit = await refundOf(pack, { way: 'credit', amount: 1_000, to: 'credit' });
  await moves(() => owner.post(REFUND, asCredit), {
    client_credit: 1_000,
    deferred_revenue: -1_000,
  });
  const cash = await refundOf(pack, { way: 'cash', amount: 2_000, to: 'cash' });
  await moves(() => owner.post(REFUND, cash), { cash_on_hand: -2_000, deferred_revenue: -2_000 });
  expect(await visits(gus)).toEqual([10]);
  // A tenth of the 9,000 that are left is earned with a visit that a late cancel used up.
  const early = await takes(gus, shop.later);
  expect(await visits(gus)).toEqual([9]);
  await moves(() => cancels(gus, early), {});
  expect(await visits(gus)).toEqual([10]);
  const late = await takes(gus, shop.today);
  const cancelled = await moves(() => cancels(gus, late), {
    deferred_revenue: -900,
    revenue_classes: 900,
  });
  expect(at(cancelled, ['state'])).toBe('late_cancelled');
  expect(await visits(gus)).toEqual([9]);
});

it('A first visit for nothing is one, and a late cancel uses it up', async () => {
  const fay = await client('Fay');
  const site = await onSite(fay);
  const buys = (code?: string): Promise<unknown> =>
    site.post('/api/v1/checkout/start', {
      studio_id: cast.studio_id,
      lines: [{ product_id: shop.single }],
      ...(code === undefined ? {} : { code }),
    });
  const first = await moves(() => buys(), {});
  expect([at(first, ['order', 'state']), at(first, ['order', 'total'])]).toEqual(['paid', 0]);
  const second = await buys();
  expect([at(second, ['order', 'state']), at(second, ['order', 'total'])]).toEqual([
    'awaiting_payment',
    2_500,
  ]);
  const free = await moves(() => buys('FREEONE'), {});
  expect([at(free, ['order', 'state']), at(free, ['order', 'discount'])]).toEqual(['paid', 2_500]);
  const again = {
    studio_id: cast.studio_id,
    lines: [{ product_id: shop.single }],
    code: 'FREEONE',
  };
  expect(await site.refused('/api/v1/checkout/start', again)).toBe('discount_used');
  expect(await visits(fay)).toEqual([1, 1]);
  const early = await takes(fay, shop.later);
  await moves(() => cancels(fay, early), {});
  expect(await visits(fay)).toEqual([1, 1]);
  const late = await takes(fay, shop.today);
  await moves(() => cancels(fay, late), {});
  expect(await visits(fay)).toEqual([0, 1]);
  // Staff can still let it pass.
  const { owner, studio_id } = cast;
  const lets = { studio_id, booking_id: late };
  await moves(() => owner.post('/api/v1/desk/forgive', lets), {});
  expect(await visits(fay)).toEqual([1, 1]);
});

it('A late cancel costs a fee where the studio asks for one, until staff let it pass', async () => {
  const { owner, studio_id } = cast;
  await setRules(costsAFee);
  const mia = await client('Mia');
  await moves(() => sell(mia.person_id, { product_id: shop.member }, [['external', 12_000]]), {
    bank: 12_000,
    deferred_revenue: 12_000,
  });
  const fee = async (): Promise<unknown> => {
    const roster = await owner.get('/api/v1/desk/roster', { studio_id, session_id: shop.today });
    const line = listAt(roster, 'items').find((one) => at(one, ['person_id']) === mia.person_id);
    return at(line, ['fee', 'amount']);
  };
  const late = await takes(mia, shop.today);
  // It is owed a day after the class, so the books hear of it then.
  const cancelled = await moves(() => cancels(mia, late), {});
  expect(at(cancelled, ['fee'])).toBe(FEES.late_cancel);
  expect(await fee()).toBe(FEES.late_cancel);
  // Then it is no late cancel any more, so she is not on the list either.
  const letPass = await owner.post('/api/v1/desk/forgive', { studio_id, booking_id: late });
  expect([at(letPass, ['state']), at(letPass, ['fee'])]).toEqual(['cancelled', null]);
  expect(await fee()).toBeUndefined();
  // Only who has a pass without a limit pays it. The others lose the visit.
  const pam = await client('Pam');
  await moves(() => sell(pam.person_id, { product_id: cast.product_id }, [['check', 15_000]]), {
    bank: 15_000,
    deferred_revenue: 15_000,
  });
  const given = await takes(pam, shop.today);
  const other = await moves(() => cancels(pam, given), {
    deferred_revenue: -1_500,
    revenue_classes: 1_500,
  });
  expect([at(other, ['fee']), at(other, ['visit_returned'])]).toEqual([null, false]);
  expect(await visits(pam)).toEqual([9]);
});

it('Who pays at the desk books without a pass, and pays once they are there', async () => {
  const { owner, studio_id } = cast;
  await setRules({ without_pass: 'at_desk' });
  const pat = await client('Pat');
  const booking_id = await moves(() => takes(pat, shop.today), {});
  await owner.post('/api/v1/desk/check-in', { studio_id, booking_id });
  const payment = async (): Promise<unknown> => {
    const roster = await owner.get('/api/v1/desk/roster', { studio_id, session_id: shop.today });
    const line = listAt(roster, 'items').find((one) => at(one, ['booking_id']) === booking_id);
    return at(line, ['payment']);
  };
  expect(await payment()).toBe('open');
  const sold = await moves(
    () => sell(pat.person_id, { product_id: cast.product_id }, [['cash', 15_000]]),
    { cash_on_hand: 15_000, deferred_revenue: 15_000 },
  );
  const pass_id = textAt(sold, 'lines', 0, 'pass_id');
  const uses = { studio_id, booking_id, pass_id };
  await moves(() => owner.post('/api/v1/desk/use-pass', uses), {});
  expect(await payment()).toBe('pass');
  expect(await visits(pat)).toEqual([9]);
});

const DAYS = ['monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday', 'sunday'];

/** A private hour for $90 with the owner, at any time of day, paid in this way. */
async function privateHour(paid: string, deposit: number | null): Promise<string> {
  const { owner, studio_id } = cast;
  const whose = { studio_id, person_id: owner.person_id };
  const told = await owner.get('/api/v1/appointments/hours', whose);
  await owner.post('/api/v1/appointments/hours/set', {
    ...whose,
    version: numberAt(told, 'hours_version'),
    hours: DAYS.map((weekday) => ({
      on: { type: 'every', weekday },
      from: '00:00',
      until: '23:45',
      open: true,
    })),
  });
  const service_id = await makeService(owner, {
    name: `Hour, ${paid}`,
    kind: 'appointment',
    capacity: 1,
  });
  const product = await owner.post('/api/v1/products/create', {
    terms: { type: 'drop_in', valid: ALWAYS },
    copy: { en: { name: `Hour, ${paid}` } },
    on_sale: false,
    coverage: [{ service_id }],
    price: 9_000,
  });
  const made = await owner.post('/api/v1/appointments/options/create', {
    option: {
      service_id,
      product_id: textAt(product, 'product_id'),
      copy: { en: { name: '60 minutes' } },
      minutes: 60,
      people_max: 1,
      held_at: 'studio',
      way: 'at_once',
      paid,
      deposit: deposit === null ? null : { amount: deposit, kept: 'late_or_no_show' },
      uses: 1,
      staff: [{ person_id: owner.person_id }],
    },
  });
  return textAt(made, 'appointment_option_id');
}

async function timeOf(person: Person, appointment_option_id: string, nth: number): Promise<string> {
  const day = dayPlus(localDay(), 4);
  const times = await person.get('/api/v1/appointments/times', {
    studio_id: cast.studio_id,
    appointment_option_id,
    from: day,
    to: day,
  });
  return textAt(times, 'items', nth, 'when', 'starts_at');
}

it('A private session asks for a deposit by card, moves early, and gives it back', async () => {
  const option = await privateHour('deposit', 3_000);
  const kim = await client('Kim');
  const site = await onSite(kim);
  const { studio_id } = cast;
  const booked = await kim.post('/api/v1/appointments/book', {
    studio_id,
    appointment_option_id: option,
    starts_at: await timeOf(kim, option, 0),
  });
  expect(at(booked, ['state'])).toBe('held');
  const booking_id = textAt(booked, 'booking_id');
  const begun = await site.post('/api/v1/checkout/start', { studio_id, booking_id, lines: [] });
  expect(numberAt(begun, 'order', 'total')).toBe(3_000);
  const ticket = new URL(textAt(begun, 'box', 'url')).hash.slice(1);
  const paid = await moves(() => boxPay(cast, ticket, 'ctoken_good', kim.ip), {
    provider_clearing: 3_000,
    deferred_revenue: 3_000,
  });
  expect(paid).toEqual({ type: 'paid' });
  const starts_at = await timeOf(kim, option, 4);
  await moves(() => kim.post('/api/v1/appointments/move', { booking_id, starts_at }), {});
  const mine = await kim.get('/api/v1/me/bookings');
  expect(at(mine, ['coming', 0, 'when', 'starts_at'])).toBe(starts_at);
  expect(at(mine, ['coming', 0, 'payment'])).toBe('deposit');
  const cancelled = await moves(() => cancels(kim, booking_id), {
    provider_clearing: -3_000,
    deferred_revenue: -3_000,
  });
  expect(at(cancelled, ['state'])).toBe('cancelled');
});

it('A deposit is paid at the desk, and the rest once they came', async () => {
  const { owner, studio_id } = cast;
  const option = await privateHour('deposit', 3_000);
  const person_id = await makeClient(owner, 'Dee', 'dee@example.com');
  const starts = Math.ceil(soon() / 900_000) * 900_000;
  const asked = {
    studio_id,
    person_id,
    appointment_option_id: option,
    instructor_id: owner.person_id,
    starts_at: new Date(starts).toISOString(),
  };
  const booked = await moves(() => owner.post('/api/v1/appointments/book-for-client', asked), {
    receivable: 3_000,
    deferred_revenue: 3_000,
  });
  const booking_id = textAt(booked, 'booking_id');
  const pays = async (amount: number): Promise<void> => {
    const owed = await owner.get('/api/v1/desk/owed', { studio_id });
    expect(listAt(owed, 'items').map((one) => at(one, ['total']))).toEqual([amount]);
    await owner.post('/api/v1/desk/sale/pay', {
      order_id: textAt(owed, 'items', 0, 'order_id'),
      payments: [{ with: 'cash', amount }],
    });
  };
  await moves(() => pays(3_000), { cash_on_hand: 3_000, receivable: -3_000 });
  await moves(() => owner.post('/api/v1/desk/check-in', { studio_id, booking_id }), {
    receivable: 6_000,
    revenue_classes: 6_000,
  });
  await moves(() => pays(6_000), { cash_on_hand: 6_000, receivable: -6_000 });
});
