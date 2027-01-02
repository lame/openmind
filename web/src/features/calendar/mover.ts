import type { RefObject } from 'react';
import type { Clash } from '../../domain/clashes.ts';
import { isSameSpot, type Spot, type Step, stepped, type Target } from '../../domain/moving.ts';
import type { Column } from './columns.ts';
import type { Lifted, Reach, Store, Watched } from './held.ts';

/** What the pointer, the keys, the bar and the copy need to know of whatever can be moved. */
export interface Mover {
  readonly store: Watched<Lifted | undefined>;
  readonly said: Store<string>;
  readonly refusal: Store<string | undefined>;
  readonly reachAt: (id: string) => Reach;
  readonly spotAt: (id: string) => Spot | undefined;
  readonly targetsFor: (columns: readonly Column[]) => readonly Target[];
  readonly liftAt: (id: string, by: 'pointer' | 'keys') => boolean;
  readonly moveTo: (spot: Spot) => void;
  readonly step: (step: Step, targets: readonly Target[]) => void;
  readonly putDown: () => void;
  readonly leave: () => void;
}

/** The stores and the timer that moving keeps, whatever is held. */
export interface MoverControl<T extends Lifted> {
  readonly store: Store<T | undefined>;
  readonly said: Store<string>;
  readonly refusal: Store<string | undefined>;
  readonly focusTimer: RefObject<ReturnType<typeof setTimeout> | undefined>;
}

/** What is particular to the thing that is moved, and to saying so. */
export interface MoverJob<T extends Lifted> {
  readonly find: (id: string, by: 'pointer' | 'keys') => T | undefined;
  readonly reachAt: (id: string) => Reach;
  readonly spotAt: (id: string) => Spot | undefined;
  readonly targetsFor: (held: T, columns: readonly Column[]) => readonly Target[];
  readonly clashAt: (spot: Spot, held: T) => Clash | undefined;
  readonly canLengthen: (held: T) => boolean;
  readonly liftedWords: (held: T) => string;
  readonly placeWords: (spot: Spot) => string;
  readonly clashWords: (clash: Clash, spot: Spot) => string;
  readonly outsideWords: (spot: Spot, held: T) => string | undefined;
  readonly staysWords: string | (() => string);
  readonly days: readonly string[];
  readonly goBeside: (by: 1 | -1) => void;
  readonly focusStop: (id: string) => void;
  readonly put: (held: T) => void;
}

const namesSomeone = (target: Target): boolean =>
  target.who !== undefined || target.room !== undefined;

const readWords = (words: string | (() => string)): string =>
  typeof words === 'function' ? words() : words;

const isHolding = <T extends Lifted>(control: MoverControl<T>): boolean =>
  control.store.get() !== undefined;

/** Lifts what stands there, after whoever asked has said that it may move. */
export function liftNow<T extends Lifted>(
  control: MoverControl<T>,
  job: MoverJob<T>,
  item: T,
): boolean {
  control.refusal.set(undefined);
  control.store.set(item);
  if (item.by === 'keys') {
    control.said.set(job.liftedWords(item));
  }
  return true;
}

function movedWords<T extends Lifted>(
  job: MoverJob<T>,
  held: T,
  spot: Spot,
  clash: Clash | undefined,
): string {
  const place = job.placeWords(spot);
  if (clash !== undefined) {
    return `${place}. ${job.clashWords(clash, spot)}`;
  }
  const outside = job.outsideWords(spot, held);
  return outside === undefined ? place : `${place}. ${outside}`;
}

function moveNow<T extends Lifted>(control: MoverControl<T>, job: MoverJob<T>, spot: Spot): void {
  const held = control.store.get();
  if (held?.stage !== 'held' || isSameSpot(held.to, spot)) {
    return;
  }
  const clash = job.clashAt(spot, held);
  control.store.set({ ...held, to: spot, clash });
  if (held.by !== 'keys') {
    return;
  }
  control.said.set(movedWords(job, held, spot, clash));
}

function stepNow<T extends Lifted>(
  control: MoverControl<T>,
  job: MoverJob<T>,
  step: Step,
  targets: readonly Target[],
): void {
  const held = control.store.get();
  if (held?.stage !== 'held') {
    return;
  }
  if (step.kind === 'length' && !job.canLengthen(held)) {
    return;
  }
  const named = targets.filter(namesSomeone);
  const usable = named.length > 0 ? named : targets;
  const next = stepped(held.to, step, usable);
  if (isSameSpot(next, held.to)) {
    return;
  }
  if (!job.days.includes(next.day)) {
    job.goBeside(step.by);
  }
  moveNow(control, job, next);
}

/** The moving area counts as empty, because the app parks the focus there when a button goes. */
function nothingElseHasFocus(): boolean {
  const active = document.activeElement;
  if (active === null || active === document.body || active === document.documentElement) {
    return true;
  }
  return (
    active instanceof HTMLElement &&
    (active.hasAttribute('data-moving-area') || active.hasAttribute('data-lower'))
  );
}

export function scheduleFocus<T extends Lifted>(
  control: MoverControl<T>,
  job: MoverJob<T>,
  id: string,
  isForced = false,
): void {
  const timer = control.focusTimer;
  if (timer.current !== undefined) {
    clearTimeout(timer.current);
  }
  timer.current = setTimeout(() => {
    timer.current = undefined;
    if (!isForced && !nothingElseHasFocus()) {
      return;
    }
    job.focusStop(id);
  }, 0);
}

export function finish<T extends Lifted>(
  control: MoverControl<T>,
  job: MoverJob<T>,
  held: T,
): void {
  control.store.set(undefined);
  scheduleFocus(control, job, held.id);
}

function leaveNow<T extends Lifted>(control: MoverControl<T>, job: MoverJob<T>): void {
  const held = control.store.get();
  if (held === undefined) {
    return;
  }
  if (held.by === 'keys') {
    control.said.set(readWords(job.staysWords));
  }
  finish(control, job, held);
}

function putDownNow<T extends Lifted>(control: MoverControl<T>, job: MoverJob<T>): void {
  const held = control.store.get();
  if (held?.stage !== 'held') {
    return;
  }
  if (isSameSpot(held.to, held.from)) {
    leaveNow(control, job);
    return;
  }
  if (held.clash !== undefined) {
    const words = `${job.clashWords(held.clash, held.to)} ${readWords(job.staysWords)}`;
    control.said.set(words);
    finish(control, job, held);
    return;
  }
  job.put(held);
}

/** Makes the mover of one kind of thing out of its control and what is particular to it. */
export function makeMover<T extends Lifted>(control: MoverControl<T>, job: MoverJob<T>): Mover {
  return {
    store: control.store,
    said: control.said,
    refusal: control.refusal,
    reachAt: (id) => job.reachAt(id),
    spotAt: (id) => job.spotAt(id),
    targetsFor: (columns) => {
      const held = control.store.get();
      return held === undefined ? [] : job.targetsFor(held, columns);
    },
    liftAt: (id, by) => {
      if (isHolding(control)) {
        return false;
      }
      const item = job.find(id, by);
      return item !== undefined && liftNow(control, job, item);
    },
    moveTo: (spot) => {
      moveNow(control, job, spot);
    },
    step: (step, targets) => {
      stepNow(control, job, step, targets);
    },
    putDown: () => {
      putDownNow(control, job);
    },
    leave: () => {
      leaveNow(control, job);
    },
  };
}
