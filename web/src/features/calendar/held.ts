import { useSyncExternalStore } from 'react';
import type { Schemas } from '../../api/client.ts';
import type { Clash } from '../../domain/clashes.ts';
import { minutesOf } from '../../domain/day-grid.ts';
import type { Spot } from '../../domain/moving.ts';
import type { Session } from './columns.ts';

export type Reach = 'none' | 'place' | 'all';

type HeldStage = 'held' | 'asked' | 'put';

export type EmailState = 'none' | 'wait' | 'sent';

export type UndoneState = 'none' | 'nobody' | 'another';

/** Something that someone has picked up, where it came from and where it would go. */
export interface Lifted {
  readonly id: string;
  readonly from: Spot;
  readonly to: Spot;
  readonly by: 'pointer' | 'keys';
  readonly clash: Clash | undefined;
  readonly stage: HeldStage;
}

/** A session that someone has picked up, where it came from and where it would go. */
export interface Held extends Lifted {
  readonly session: Session;
}

/** What went through, for the line that says it and can put it back. */
export interface DoneMove {
  readonly key: number;
  readonly held: Held;
  readonly isSeries: boolean;
  readonly series: Schemas['SeriesInfo'] | undefined;
  readonly newSeriesId: string | undefined;
  readonly emailState: EmailState;
  /** Not known for a series. */
  readonly emailCount: number | undefined;
  readonly isUndoing: boolean;
  readonly undone: UndoneState | undefined;
}

/** The reading half of a store, for whoever only watches it. */
export interface Watched<T> {
  readonly get: () => T;
  readonly subscribe: (onChange: () => void) => () => void;
}

/** One small value that components watch, so that only those that use it draw again. */
export interface Store<T> extends Watched<T> {
  readonly set: (value: T) => void;
}

/** Makes a store that tells its listeners only when its value really changes. */
export function makeStore<T>(initial: T): Store<T> {
  let value = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => value,
    set: (next) => {
      if (Object.is(next, value)) {
        return;
      }
      value = next;
      for (const one of listeners) {
        one();
      }
    },
    subscribe: (onChange) => {
      listeners.add(onChange);
      return () => {
        listeners.delete(onChange);
      };
    },
  };
}

/** Where a session stands, in the same shape as a place it can be moved to. */
export const spotOf = (session: Session): Spot => ({
  day: session.when.day,
  start: minutesOf(session.when.time),
  minutes: session.plan.minutes,
  who: session.plan.instructor_id,
  room: session.plan.room_id,
});

/** One picked part of a store, compared so that a change elsewhere draws nothing again. */
export function useHeldPart<T, Part>(store: Watched<T>, pick: (value: T) => Part): Part {
  return useSyncExternalStore(store.subscribe, () => pick(store.get()));
}

/** The whole of what is held, drawn again whenever any part of it changes. */
export const useHeld = <T extends Lifted>(store: Watched<T | undefined>): T | undefined =>
  useHeldPart(store, (held) => held);
