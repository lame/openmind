import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import { firstFree } from '../../domain/clashes.ts';
import { onClock } from '../../domain/days.ts';
import { clockAt, type Spot } from '../../domain/moving.ts';
import { usePlatform } from '../../platform/platform.ts';
import { useAsked } from '../../parts/asked.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import type { Leaving } from '../../ui/side-panel.tsx';
import type { Session } from './columns.ts';
import { type Store, makeStore, spotOf } from './held.ts';
import type { CalendarPlace } from './place.ts';
import { type PlanMark, type PlanTarget, takenOf } from './plan-values.ts';

export interface PlanOpen {
  readonly id: number;
  readonly source: 'button' | 'asked' | 'place' | 'copy';
  readonly day: string;
  readonly time: string;
  readonly target: PlanTarget;
  readonly spanMinutes: number | undefined;
  readonly copy: Session | undefined;
  readonly opener: HTMLElement | undefined;
}

export interface PlanPlace {
  readonly day: string;
  readonly start: number;
  readonly minutes: number | undefined;
  readonly target: PlanTarget;
}

export interface PlanResult {
  readonly sessionId?: string | undefined;
  readonly words: string;
}

/** What the calendar can do with a place while a new session is being planned. */
export interface Planning {
  readonly mark: Store<PlanMark | undefined>;
  readonly pull: Store<PlanMark | undefined>;
  readonly open: PlanOpen | undefined;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly canPlan: boolean;
  readonly openFromButton: (opener: HTMLElement | undefined) => void;
  readonly openFromPlace: (place: PlanPlace) => void;
  readonly openCopy: (session: Session) => void;
  readonly close: () => void;
  readonly closeQuietly: () => void;
  /** What was planned went through. The form may have given way to another one meanwhile. */
  readonly finish: (id: number, result: PlanResult) => void;
  readonly preview: (mark: PlanMark | undefined) => void;
}

interface PlanningInput {
  readonly studio: Studio;
  readonly sessions: readonly Session[];
  readonly days: readonly string[];
  readonly today: string;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly leaving: Leaving;
  readonly go: (change: Partial<CalendarPlace>) => void;
  readonly hasSession: boolean;
  readonly closeSession: (change: Partial<CalendarPlace>) => void;
  readonly focusStop: (id: string) => void;
  readonly said: Store<string>;
}

interface Latest extends PlanningInput {
  readonly now: () => Date;
  readonly askedOnClosed: () => void;
}

interface ReturnTo {
  readonly element: HTMLElement | undefined;
}

interface Control {
  readonly mark: Store<PlanMark | undefined>;
  readonly pull: Store<PlanMark | undefined>;
  readonly setOpen: (next: PlanOpen | undefined) => void;
  readonly latest: RefObject<Latest>;
  readonly openRef: { current: PlanOpen | undefined };
  readonly returnTo: RefObject<ReturnTo | undefined>;
  readonly focusTimer: RefObject<ReturnType<typeof setTimeout> | undefined>;
  readonly askedHandled: RefObject<boolean>;
  nextId: number;
}

function putOpen(control: Control, next: PlanOpen | undefined): void {
  control.openRef.current = next;
  if (next === undefined) {
    control.mark.set(undefined);
    control.pull.set(undefined);
  }
  control.setOpen(next);
}

function closeQuietlyNow(control: Control): void {
  control.returnTo.current = undefined;
  control.latest.current.askedOnClosed();
  putOpen(control, undefined);
}

function closeNow(control: Control): void {
  control.returnTo.current = { element: control.openRef.current?.opener };
  control.latest.current.askedOnClosed();
  putOpen(control, undefined);
}

function scheduleFocus(control: Control, id: string | undefined): void {
  if (control.focusTimer.current !== undefined) {
    clearTimeout(control.focusTimer.current);
  }
  control.focusTimer.current = setTimeout(() => {
    control.focusTimer.current = undefined;
    control.latest.current.focusStop(id ?? '');
  }, 0);
}

function finishNow(control: Control, id: number, result: PlanResult): void {
  control.latest.current.said.set(result.words);
  if (control.openRef.current?.id !== id) {
    return;
  }
  control.returnTo.current = undefined;
  control.latest.current.askedOnClosed();
  putOpen(control, undefined);
  scheduleFocus(control, result.sessionId);
}

function applyOpen(control: Control, next: PlanOpen, dayChange: string | undefined): void {
  const latest = control.latest.current;
  const newDay =
    dayChange !== undefined && !latest.days.includes(dayChange) ? dayChange : undefined;
  if (latest.hasSession) {
    const change: Partial<CalendarPlace> =
      newDay === undefined ? { session: undefined } : { session: undefined, day: newDay };
    latest.closeSession(change);
  } else if (newDay !== undefined) {
    latest.go({ day: newDay, session: undefined });
  }
  putOpen(control, next);
}

function openWith(control: Control, next: PlanOpen, dayChange: string | undefined): void {
  const latest = control.latest.current;
  const run = () => {
    applyOpen(control, next, dayChange);
  };
  if (latest.hasSession || control.openRef.current !== undefined) {
    latest.leaving.leave(run);
  } else {
    run();
  }
}

function defaultDay(latest: Latest): string {
  return latest.days.includes(latest.today) ? latest.today : (latest.days[0] ?? latest.today);
}

function openAtDefault(
  control: Control,
  source: 'button' | 'asked',
  opener: HTMLElement | undefined,
) {
  const latest = control.latest.current;
  const next: PlanOpen = {
    id: control.nextId,
    source,
    day: defaultDay(latest),
    time: '09:00',
    target: {},
    spanMinutes: undefined,
    copy: undefined,
    opener,
  };
  control.nextId += 1;
  openWith(control, next, undefined);
}

function nextFreeOf(
  session: Session,
  latest: Latest,
): { readonly day: string; readonly time: string } {
  const clock = onClock(latest.studio.time_zone, latest.now());
  const base = spotOf(session);
  const isNewDay = session.when.day < clock.day;
  const start = base.start + (isNewDay ? 0 : base.minutes);
  const spot: Spot = {
    ...base,
    day: isNewDay ? clock.day : session.when.day,
    start,
    room: session.appointment_option_id == null ? base.room : null,
  };
  const others = takenOf(latest.sessions.filter((one) => one.session_id !== session.session_id));
  const free = firstFree(spot, others, clock);
  return { day: free.day, time: clockAt(free.start) };
}

function openCopyNow(control: Control, session: Session): void {
  const latest = control.latest.current;
  const free = nextFreeOf(session, latest);
  const next: PlanOpen = {
    id: control.nextId,
    source: 'copy',
    day: free.day,
    time: free.time,
    target: {},
    spanMinutes: undefined,
    copy: session,
    opener: undefined,
  };
  control.nextId += 1;
  openWith(control, next, free.day);
}

function openPlaceNow(control: Control, place: PlanPlace): void {
  const next: PlanOpen = {
    id: control.nextId,
    source: 'place',
    day: place.day,
    time: clockAt(place.start),
    target: place.target,
    spanMinutes: place.minutes,
    copy: undefined,
    opener: undefined,
  };
  control.nextId += 1;
  openWith(control, next, undefined);
}

function makePlanning(
  control: Control,
  open: PlanOpen | undefined,
  canEdit: boolean,
  mayBook: boolean,
): Planning {
  return {
    mark: control.mark,
    pull: control.pull,
    open,
    canEdit,
    mayBook,
    canPlan: canEdit || mayBook,
    openFromButton: (opener) => {
      openAtDefault(control, 'button', opener);
    },
    openFromPlace: (place) => {
      openPlaceNow(control, place);
    },
    openCopy: (session) => {
      openCopyNow(control, session);
    },
    close: () => {
      closeNow(control);
    },
    closeQuietly: () => {
      closeQuietlyNow(control);
    },
    finish: (id, result) => {
      finishNow(control, id, result);
    },
    preview: (mark) => {
      control.pull.set(mark);
    },
  };
}

function usePlanControl(
  mark: Store<PlanMark | undefined>,
  pull: Store<PlanMark | undefined>,
  setOpen: (next: PlanOpen | undefined) => void,
  latest: RefObject<Latest>,
): Control {
  const openRef = useRef<PlanOpen | undefined>(undefined);
  const returnTo = useRef<ReturnTo | undefined>(undefined);
  const focusTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const askedHandled = useRef(false);
  return useMemo<Control>(
    () => ({
      mark,
      pull,
      setOpen,
      latest,
      openRef,
      returnTo,
      focusTimer,
      askedHandled,
      nextId: 0,
    }),
    [mark, pull, setOpen, latest, openRef, returnTo, focusTimer, askedHandled],
  );
}

function useReturnFocus(control: Control, open: PlanOpen | undefined): void {
  const { returnTo, latest } = control;
  useEffect(() => {
    if (open !== undefined) {
      return;
    }
    const at = returnTo.current;
    returnTo.current = undefined;
    if (at === undefined) {
      return;
    }
    const element = at.element;
    if (element?.isConnected === true) {
      element.focus();
    } else {
      latest.current.focusStop('');
    }
  }, [open, returnTo, latest]);
}

function useAskedPlan(control: Control, isAsked: boolean): void {
  const { askedHandled } = control;
  useEffect(() => {
    if (!isAsked) {
      askedHandled.current = false;
      return;
    }
    if (askedHandled.current) {
      return;
    }
    askedHandled.current = true;
    const latest = control.latest.current;
    if (latest.canEdit || latest.mayBook) {
      openAtDefault(control, 'asked', undefined);
    }
  }, [isAsked, control, askedHandled]);
}

/** Keeps what is being planned, and the place that the grid marks for it. */
export function usePlanning(props: PlanningInput): Planning {
  const { now } = usePlatform();
  const asked = useAsked('add');
  const [open, setOpen] = useState<PlanOpen | undefined>(undefined);
  const [mark] = useState(() => makeStore<PlanMark | undefined>(undefined));
  const [pull] = useState(() => makeStore<PlanMark | undefined>(undefined));
  const latest = useRef<Latest>({
    ...props,
    now,
    askedOnClosed: asked.onClosed,
  });
  useEffect(() => {
    latest.current = { ...props, now, askedOnClosed: asked.onClosed };
  });
  const control = usePlanControl(mark, pull, setOpen, latest);
  useEffect(
    () => () => {
      if (control.focusTimer.current !== undefined) {
        clearTimeout(control.focusTimer.current);
      }
    },
    [control.focusTimer],
  );
  useReturnFocus(control, open);
  useAskedPlan(control, asked.isAsked);
  return useMemo(
    () => makePlanning(control, open, props.canEdit, props.mayBook),
    [control, open, props.canEdit, props.mayBook],
  );
}
