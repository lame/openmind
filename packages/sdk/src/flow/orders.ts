import type { Failure, Outcome, Schemas } from '../calls.ts';
import type { Studio } from '../client.ts';
import type { Pending } from './pending.ts';
import type { Press } from './presses.ts';
import type { Extras, Step, Stopped, Wanted } from './steps.ts';

/** What one move of the visitor ends in: the next step, the same one with a failure, or both. */
export type Next = Step | Failure | Refreshed;

export interface Refreshed {
  readonly type: 'refreshed';
  readonly step: Step;
  readonly failure: Failure;
}

export interface Around {
  readonly studio: Studio;
  readonly wanted: Wanted;
  readonly press: Press;
  readonly pending: Pending;
}

type Checkout = Schemas['Checkout'];

export async function done(
  { studio }: Around,
  booking: string | null,
  order: string | null,
): Promise<Next> {
  const who = await studio.read('/api/v1/sites/session/who');
  const formsToSign = who.type === 'ok' ? who.value.forms_to_sign : 0;
  return { type: 'done', booking, order, formsToSign };
}

/** While one of these holds, money may still be taken. */
const OPEN: readonly Schemas['PaymentState'][] = [
  'starting',
  'needs_client',
  'processing',
  'uncertain',
  'cancelling',
];
/** The box has nothing to do for these. */
const UNDER_WAY: readonly Schemas['PaymentState'][] = ['processing', 'uncertain', 'cancelling'];

const isPaid = ({ order }: Checkout): boolean =>
  order.state !== 'awaiting_payment' && order.state !== 'open' && order.state !== 'void';

/** Why nothing more can be paid for this order. */
function overWith({ order, payment, box }: Checkout): Stopped | undefined {
  if (payment?.failure === 'sent_back') {
    return { type: 'money_goes_back' };
  }
  const mayStillTake = payment ? OPEN.includes(payment.state) : false;
  // The server ends an order whose time is over only when the next one begins.
  return order.state === 'void' || (!box && !mayStillTake) ? { type: 'order_over' } : undefined;
}

/** Still to pay: in the box, unless a bank works on it already. */
function toPay({ order, payment, place, box }: Checkout): Step {
  const isUnderWay = payment ? UNDER_WAY.includes(payment.state) : false;
  return !box || isUnderWay
    ? { type: 'asking', orderId: order.order_id }
    : { type: 'pay', order, box, keptUntil: place?.kept_until ?? null };
}

function paid(around: Around, { order, place }: Checkout): Promise<Next> | Next {
  if (place?.state === 'waitlisted') {
    return { type: 'waiting', booking: place.booking_id, order: order.order_id };
  }
  return done(around, place?.state === 'booked' ? place.booking_id : null, order.order_id);
}

/** What became of an order. It is remembered until that is sure. */
async function settle(around: Around, outcome: Outcome<Checkout>): Promise<Next> {
  if (outcome.type !== 'ok') {
    return outcome;
  }
  const checkout = outcome.value;
  if (isPaid(checkout)) {
    around.pending.forget();
    return paid(around, checkout);
  }
  const why = overWith(checkout);
  if (why !== undefined) {
    around.pending.forget();
    return { type: 'stopped', why };
  }
  around.pending.set(checkout.order.order_id);
  return toPay(checkout);
}

export async function start(
  around: Around,
  lines: readonly Schemas['SaleLine'][],
  booking_id: string | null,
  { code, useCredit, siteData }: Extras,
): Promise<Next> {
  const outcome = await around.press('/api/v1/checkout/start', {
    studio_id: around.wanted.studioId,
    lines,
    booking_id,
    // An empty field of a form is no code.
    ...(code ? { code } : {}),
    ...(useCredit === undefined ? {} : { use_credit: useCredit }),
    ...(siteData === undefined ? {} : { site_data: siteData }),
  });
  return settle(around, outcome);
}

/** Each question is a new one: with the key of an earlier one, the answer would be the old one. */
export async function check(around: Around, order_id: string): Promise<Next> {
  return settle(around, await around.studio.act('/api/v1/checkout/check', { order_id }));
}

export async function leave(around: Around, order_id: string): Promise<Next> {
  return settle(around, await around.studio.act('/api/v1/checkout/leave', { order_id }));
}

/** The order that the visitor began before a reload, or before they had to sign in again. */
export async function goOn(around: Around): Promise<Next | undefined> {
  const order = around.pending.get();
  if (order === null) {
    return undefined;
  }
  const next = await check(around, order);
  if (next.type === 'problem' && next.problem.code === 'not_found') {
    // Someone else has signed in since.
    around.pending.forget();
    return undefined;
  }
  return next.type === 'stopped' && next.why.type === 'order_over' ? undefined : next;
}
