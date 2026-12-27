import type { Failure, Schemas } from '../calls.ts';
import { type Around, done, goOn, type Next, start } from './orders.ts';
import type { Extras, Step } from './steps.ts';

type Options = Schemas['BookingOptions'];

/** Where a visitor stands who may have a booking for the class already. */
async function standing(around: Around, options: Options): Promise<Next> {
  const { state, booking_id } = options;
  if (!booking_id) {
    return { type: 'how', options };
  }
  if (state === 'waitlisted') {
    return { type: 'waiting', booking: booking_id, order: null };
  }
  // A place that is only kept or offered still waits for a pass, a payment or a yes.
  return state === 'held' || state === 'offered'
    ? { type: 'how', options }
    : done(around, booking_id, null);
}

const notPossible = ({ problem, opens_at }: Options): Step => ({
  type: 'stopped',
  why: { type: 'not_possible', code: problem ?? null, opensAt: opens_at ?? null },
});

/** Where someone goes on who has just signed in, or comes back to the page. */
export async function resume(around: Around): Promise<Next> {
  return (await goOn(around)) ?? choice(around);
}

/** What someone who is signed in can do. */
export async function choice({ studio, wanted, ...around }: Around): Promise<Next> {
  if (wanted.type === 'products') {
    return { type: 'order' };
  }
  const { sessionId: session_id, personId: person_id = null } = wanted;
  const outcome = await studio.read('/api/v1/bookings/options', { session_id, person_id });
  if (outcome.type !== 'ok') {
    return outcome;
  }
  const { outlook } = outcome.value;
  if (outlook === 'not_possible') {
    return notPossible(outcome.value);
  }
  return outlook === 'booked'
    ? standing({ studio, wanted, ...around }, outcome.value)
    : { type: 'how', options: outcome.value };
}

/** Refused, such as for a class that is full by now: with what can be done instead. */
async function refreshed(around: Around, failure: Failure): Promise<Next> {
  if (failure.type !== 'problem' || SENDS_AWAY.includes(failure.problem.code)) {
    return failure;
  }
  const step = await choice(around);
  return step.type === 'how' || step.type === 'stopped' || step.type === 'waiting'
    ? { type: 'refreshed', step, failure }
    : failure;
}
const SENDS_AWAY: readonly string[] = ['needs_sign_in', 'on_our_pages_only'];

type How = Pick<Schemas['BookSession'], 'pass_id' | 'wait'>;

/** Books, keeps a place to pay for, or waits in line. */
export async function book(around: Around, how: How): Promise<Next> {
  const { wanted, press } = around;
  if (wanted.type === 'products') {
    return choice(around);
  }
  const { sessionId: session_id, personId: person_id = null } = wanted;
  const outcome = await press('/api/v1/bookings/create', { session_id, person_id, ...how });
  if (outcome.type !== 'ok') {
    return refreshed(around, outcome);
  }
  const { booking_id, state } = outcome.value;
  if (state === 'waitlisted') {
    return { type: 'waiting', booking: booking_id, order: null };
  }
  return state === 'booked' ? done(around, booking_id, null) : choice(around);
}

/** Keeps the place first, so that nobody pays for one that is gone. */
export async function buy(around: Around, product_id: string, extras: Extras): Promise<Next> {
  const next = await book(around, {});
  const { wanted } = around;
  // Without a place that is only kept there is nothing to pay for.
  if (wanted.type === 'products' || next.type !== 'how' || next.options.state !== 'held') {
    return next;
  }
  const line = { product_id, for_person_id: wanted.personId ?? null };
  const begun = await start(around, [line], next.options.booking_id ?? null, extras);
  // The place is kept by now, and the visitor chooses again.
  return begun.type === 'problem' && !SENDS_AWAY.includes(begun.problem.code)
    ? { type: 'refreshed', step: next, failure: begun }
    : begun;
}
