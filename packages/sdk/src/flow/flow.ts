import type { Failure } from '../calls.ts';
import type { Studio } from '../client.ts';
import { type Around, check, leave, type Next, start } from './orders.ts';
import { pending } from './pending.ts';
import { book, buy, choice } from './places.ts';
import { presses } from './presses.ts';
import type { BookingFlow, FlowState, Step, Wanted } from './steps.ts';
import * as who from './who.ts';

export interface FlowOptions {
  /**
   * Where a person with a second factor comes back to from our page: a page of this website that
   * calls `begin` too. Without it, the page they are on.
   */
  readonly returnTo?: string;
}

/** The state, and one move at a time, so that a second press can't overtake the first. */
function track() {
  const listeners = new Set<(state: FlowState) => void>();
  let state: FlowState = { step: { type: 'choose' }, isBusy: false, failure: null };
  const become = (changed: Partial<FlowState>): void => {
    state = { ...state, ...changed };
    for (const listener of listeners) {
      listener(state);
    }
  };
  let lookAfter: (() => Promise<Next>) | undefined;

  async function go(move: () => Promise<Next>): Promise<void> {
    if (state.isBusy) {
      return;
    }
    become({ isBusy: true, failure: null });
    become({ ...stepOrFailure(await move()), isBusy: false });
    const look = lookAfter;
    lookAfter = undefined;
    if (look !== undefined) {
      await go(look);
    }
  }

  return {
    now: () => state,
    subscribe: (listener: (state: FlowState) => void) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    go,
    /** The box says only once that something happened, so a look waits for its turn. */
    look: async (move: () => Promise<Next>): Promise<void> => {
      if (state.isBusy) {
        lookAfter = move;
      } else {
        await go(move);
      }
    },
  };
}

function stepOrFailure(next: Next): Partial<FlowState> {
  if (next.type === 'offline' || next.type === 'not_listed') {
    return { failure: next };
  }
  if (next.type === 'refreshed') {
    return { step: next.step, failure: next.failure };
  }
  return next.type === 'problem' ? afterProblem(next) : { step: next };
}

function afterProblem(failure: Extract<Failure, { type: 'problem' }>): Partial<FlowState> {
  const { code, params } = failure.problem;
  const url = params?.['url'];
  if (code === 'on_our_pages_only' && typeof url === 'string') {
    return { step: { type: 'elsewhere', url, why: 'our_pages_only' } };
  }
  return code === 'needs_sign_in' ? { step: { type: 'who' } } : { failure };
}

function orderOf(step: Step): string | undefined {
  if (step.type === 'pay') {
    return step.order.order_id;
  }
  return step.type === 'asking' ? step.orderId : undefined;
}

/** Gives the order up. The visitor can then choose in another way. */
async function giveUp(around: Around, order: string): Promise<Next> {
  const next = await leave(around, order);
  // It may have been paid just before.
  const isOver = next.type === 'stopped' && next.why.type === 'order_over';
  return isOver ? choice(around) : next;
}

/**
 * The steps of booking a class or buying something, from the choice to "you are booked". It has no
 * texts, no look and no timers: a website draws each step as it likes.
 */
export function bookingFlow(
  studio: Studio,
  wanted: Wanted,
  { returnTo }: FlowOptions = {},
): BookingFlow {
  const around: Around = {
    studio,
    wanted,
    press: presses(studio),
    pending: pending(studio, wanted),
  };
  const { now, subscribe, go, look } = track();
  const back = (): string => returnTo ?? globalThis.location.href;
  /** Of the order at the moment when its turn comes. */
  const withOrder = (move: (order: string) => Promise<Next>) => async (): Promise<Next> => {
    const { step } = now();
    const order = orderOf(step);
    return order === undefined ? step : move(order);
  };
  return {
    now,
    subscribe,
    begin: () => go(() => who.begin(around)),
    email: (to, language) => go(() => who.email(around, to, language)),
    code: async (typed) => {
      const { step } = now();
      if (step.type === 'code') {
        await go(() => who.code(around, back, step.challengeId, typed));
      }
    },
    name: (typed) => go(() => who.name(around, typed)),
    book: (pass_id) => go(() => book(around, pass_id === undefined ? {} : { pass_id })),
    wait: () => go(() => book(around, { wait: true })),
    buy: (product, extras = {}) => go(() => buy(around, product, extras)),
    order: async (extras = {}) => {
      if (wanted.type === 'products') {
        await go(() => start(around, wanted.lines, null, extras));
      }
    },
    look: () => look(withOrder((order) => check(around, order))),
    leave: () => go(withOrder((order) => giveUp(around, order))),
  };
}
