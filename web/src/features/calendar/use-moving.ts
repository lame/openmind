import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import type { Failure, Outcome, Schemas } from '../../api/client.ts';
import type { Acting } from '../../api/hooks.ts';
import { useAct } from '../../api/hooks.ts';
import { type Clash, clashOf } from '../../domain/clashes.ts';
import { momentOn, onClock } from '../../domain/days.ts';
import {
  clockAt,
  emailsWait,
  isSameSpot,
  type Spot,
  type Step,
  stepped,
  type Target,
} from '../../domain/moving.ts';
import { explain } from '../../i18n/explain.ts';
import type { AppLanguage, Messages } from '../../i18n/messages.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { can, type Me, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { type OfficeOption, useOfficeOptions } from '../../parts/staff.ts';
import { usePlatform } from '../../platform/platform.ts';
import { isSessionOver } from './box-facts.tsx';
import type { Column, Session, StaffLine } from './columns.ts';
import {
  type DoneMove,
  type EmailState,
  type Held,
  makeStore,
  type Reach,
  type Store,
  spotOf,
  type UndoneState,
} from './held.ts';
import { type ClashLook, clashWords, doneWords, placeWords, sessionName } from './moving-text.ts';
import { useIsOwn } from './own.ts';
import type { CalendarPlace, View } from './place.ts';
import { takenOf, targetOfColumn } from './plan-values.ts';
import { needsQuestion, sendMove, sendUndo, seriesInput, type UndoSent } from './send-move.ts';
import { dayBeside } from './shown-days.ts';

type Series = Schemas['SeriesInfo'];

/** What the question about a move answers. */
export interface MoveAnswer {
  readonly choice: 'one' | 'series';
  readonly series: Series | undefined;
  readonly reach: Schemas['SeriesReach'] | undefined;
}

/** What the calendar can do with a session while someone picks it up and moves it. */
export interface Moving {
  readonly store: Store<Held | undefined>;
  readonly said: Store<string>;
  readonly refusal: Store<string | undefined>;
  readonly done: Store<DoneMove | undefined>;
  readonly reachOf: (session: Session) => Reach;
  readonly targetsFor: (session: Session, columns: readonly Column[]) => readonly Target[];
  readonly lift: (session: Session, by: 'pointer' | 'keys') => boolean;
  readonly moveTo: (spot: Spot) => void;
  readonly step: (step: Step, targets: readonly Target[]) => void;
  readonly putDown: () => void;
  readonly answer: (answer: MoveAnswer) => void;
  readonly leave: () => void;
  readonly undo: () => void;
  readonly emailsSent: (key: number) => void;
  readonly dismissDone: (key: number) => void;
  readonly nameOf: (serviceId: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
}

interface MovingInput {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly days: readonly string[];
  readonly day: string;
  readonly view: View;
  readonly isNarrow: boolean;
  readonly canEdit: boolean;
  readonly go: (change: Partial<CalendarPlace>) => void;
  readonly focusStop: (id: string) => void;
}

interface Latest extends MovingInput {
  readonly me: Me | null | undefined;
  readonly isOwn: (session: Session) => boolean;
  readonly options: readonly OfficeOption[];
  readonly nameOf: (serviceId: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
  readonly texts: Messages['calendarPage'];
  readonly language: AppLanguage;
  readonly now: () => Date;
  readonly actChange: Acting<'/api/v1/sessions/change'>['act'];
  readonly actMove: Acting<'/api/v1/appointments/move-for-client'>['act'];
  readonly actSeries: Acting<'/api/v1/series/change'>['act'];
}

interface Control {
  readonly store: Store<Held | undefined>;
  readonly said: Store<string>;
  readonly refusal: Store<string | undefined>;
  readonly done: Store<DoneMove | undefined>;
  readonly latest: RefObject<Latest>;
  readonly focusTimer: RefObject<ReturnType<typeof setTimeout> | undefined>;
  nextDoneKey: number;
}

function canReach(session: Session, latest: Latest): Reach {
  if (session.state !== 'draft' && session.state !== 'open') {
    return 'none';
  }
  if (isSessionOver(session, latest.now())) {
    return 'none';
  }
  if (session.appointment_option_id == null) {
    return latest.canEdit ? 'all' : 'none';
  }
  if (session.client == null) {
    return 'none';
  }
  const mayBook = can(latest.me, 'bookings.edit', latest.studio.studio_id);
  return mayBook || latest.isOwn(session) ? 'place' : 'none';
}

function lookOf(latest: Latest): ClashLook {
  return {
    texts: latest.texts.moving,
    language: latest.language,
    staff: latest.staff,
    studio: latest.studio,
    sessions: latest.sessions,
    nameOf: latest.nameOf,
    nameOfOption: latest.nameOfOption,
  };
}

const optionHas = (option: OfficeOption | undefined, who: string | null | undefined): boolean =>
  option !== undefined && who != null && option.option.staff.some((one) => one.person_id === who);

function privateTarget(column: Column, base: Target, option: OfficeOption | undefined): Target {
  if (column.kind !== 'teacher' || column.who == null) {
    return base;
  }
  return optionHas(option, column.who) ? { ...base, who: column.who } : base;
}

function targetsAt(
  session: Session,
  columns: readonly Column[],
  latest: Latest,
): readonly Target[] {
  const isPrivate = session.appointment_option_id != null;
  const mayBook = can(latest.me, 'bookings.edit', latest.studio.studio_id);
  const option = mayBook
    ? latest.options.find((one) => one.appointment_option_id === session.appointment_option_id)
    : undefined;
  return columns.map((column) =>
    isPrivate
      ? privateTarget(column, { day: column.day }, option)
      : { day: column.day, ...targetOfColumn(column) },
  );
}

function heldClash(spot: Spot, held: Held, latest: Latest): Clash | undefined {
  const checked = held.session.appointment_option_id == null ? spot : { ...spot, room: null };
  return clashOf(checked, takenOf(latest.sessions), {
    id: held.session.session_id,
    now: onClock(latest.studio.time_zone, latest.now()),
    was: held.from,
  });
}

function liftNow(control: Control, session: Session, by: 'pointer' | 'keys'): boolean {
  const latest = control.latest.current;
  const reach = canReach(session, latest);
  if (reach === 'none') {
    return false;
  }
  const spot = spotOf(session);
  control.refusal.set(undefined);
  control.store.set({ session, from: spot, to: spot, by, clash: undefined, stage: 'held' });
  if (by === 'keys') {
    const look = lookOf(latest);
    const name = sessionName(session, look);
    const isFixed = reach === 'place' || (latest.view === 'month' && !latest.isNarrow);
    const text = isFixed ? latest.texts.moving.liftedFixed(name) : latest.texts.moving.lifted(name);
    control.said.set(text);
  }
  return true;
}

function moveNow(control: Control, spot: Spot): void {
  const held = control.store.get();
  if (held?.stage !== 'held' || isSameSpot(held.to, spot)) {
    return;
  }
  const latest = control.latest.current;
  const clash = heldClash(spot, held, latest);
  control.store.set({ ...held, to: spot, clash });
  if (held.by !== 'keys') {
    return;
  }
  const look = lookOf(latest);
  const place = placeWords(spot, look);
  const words = clash === undefined ? place : `${place}. ${clashWords(clash, spot, look)}`;
  control.said.set(words);
}

const namesSomeone = (target: Target): boolean =>
  target.who !== undefined || target.room !== undefined;

function stepNow(control: Control, step: Step, targets: readonly Target[]): void {
  const held = control.store.get();
  if (held?.stage !== 'held') {
    return;
  }
  if (step.kind === 'length' && held.session.appointment_option_id != null) {
    return;
  }
  const named = targets.filter(namesSomeone);
  const usable = named.length > 0 ? named : targets;
  const next = stepped(held.to, step, usable);
  if (isSameSpot(next, held.to)) {
    return;
  }
  const latest = control.latest.current;
  if (!latest.days.includes(next.day)) {
    latest.go({ day: dayBeside(latest.view, latest.day, step.by, latest.isNarrow) });
  }
  moveNow(control, next);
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

function scheduleFocus(control: Control, id: string, isForced = false): void {
  const timer = control.focusTimer;
  if (timer.current !== undefined) {
    clearTimeout(timer.current);
  }
  const latest = control.latest.current;
  timer.current = setTimeout(() => {
    timer.current = undefined;
    if (!isForced && !nothingElseHasFocus()) {
      return;
    }
    latest.focusStop(id);
  }, 0);
}

function finish(control: Control, held: Held): void {
  control.store.set(undefined);
  scheduleFocus(control, held.session.session_id);
}

function leaveNow(control: Control): void {
  const held = control.store.get();
  if (held === undefined) {
    return;
  }
  if (held.by === 'keys') {
    control.said.set(control.latest.current.texts.moving.stays);
  }
  finish(control, held);
}

interface DoneInput {
  readonly held: Held;
  readonly isSeries: boolean;
  readonly series: Series | undefined;
  readonly newSeriesId: string | undefined;
  readonly answer: MoveAnswer;
}

/** How many emails go out. Of a series nobody knows: who booked several times gets only one. */
function emailCountOf(held: Held, answer: MoveAnswer): number | undefined {
  if (answer.choice === 'series') {
    return answer.reach?.bookings === 0 ? 0 : undefined;
  }
  // Whoever only waits hears of the time once they get a place.
  return held.session.appointment_option_id == null ? held.session.booked : 1;
}

function emailStateOf(latest: Latest, held: Held, count: number | undefined): EmailState {
  if (!held.session.clients_are_told || count === 0) {
    return 'none';
  }
  // The server looks at the earlier one of the old and the new time.
  const starts = [held.from, held.to].map(({ day, start }) =>
    momentOn(latest.studio.time_zone, { day, time: clockAt(start) }),
  );
  const isEarly = starts.every((one) => emailsWait(latest.now(), new Date(one)));
  return isEarly ? 'wait' : 'sent';
}

function recordDone(control: Control, input: DoneInput): void {
  const latest = control.latest.current;
  const emailCount = emailCountOf(input.held, input.answer);
  control.nextDoneKey += 1;
  const done: DoneMove = {
    key: control.nextDoneKey,
    held: input.held,
    isSeries: input.isSeries,
    series: input.series,
    newSeriesId: input.newSeriesId,
    emailState: emailStateOf(latest, input.held, emailCount),
    emailCount,
    isUndoing: false,
    undone: undefined,
  };
  control.done.set(done);
  control.said.set(doneWords(done, lookOf(latest), true));
}

function refusePut(control: Control, held: Held, outcome: Failure): void {
  const latest = control.latest.current;
  const words = explain(outcome, latest.language);
  control.refusal.set(words);
  control.said.set(words);
  finish(control, held);
}

function settlePut(
  control: Control,
  held: Held,
  outcome: Outcome<unknown>,
  input: DoneInput,
): void {
  if (outcome.type !== 'ok') {
    refusePut(control, held, outcome);
    return;
  }
  recordDone(control, input);
  finish(control, held);
}

async function sendOne(control: Control, held: Held, answer: MoveAnswer): Promise<void> {
  const latest = control.latest.current;
  const sent = sendMove({ studio: latest.studio, session: held.session, to: held.to });
  if (sent === undefined) {
    finish(control, held);
    return;
  }
  const outcome =
    sent.path === '/api/v1/sessions/change'
      ? await latest.actChange(sent.input)
      : await latest.actMove(sent.input);
  settlePut(control, held, outcome, {
    held,
    isSeries: false,
    series: undefined,
    newSeriesId: undefined,
    answer,
  });
}

async function sendSeries(
  control: Control,
  held: Held,
  answer: MoveAnswer,
  series: Series,
): Promise<void> {
  const latest = control.latest.current;
  const outcome = await latest.actSeries(seriesInput(latest.studio.studio_id, held, series));
  settlePut(control, held, outcome, {
    held,
    isSeries: true,
    series,
    newSeriesId: outcome.type === 'ok' ? outcome.value.series_id : undefined,
    answer,
  });
}

async function runAnswer(control: Control, answer: MoveAnswer): Promise<void> {
  const held = control.store.get();
  if (held?.stage !== 'asked') {
    return;
  }
  control.store.set({ ...held, stage: 'put' });
  if (answer.choice === 'series' && answer.series !== undefined) {
    await sendSeries(control, held, answer, answer.series);
    return;
  }
  await sendOne(control, held, answer);
}

async function putDownNow(control: Control): Promise<void> {
  const held = control.store.get();
  if (held?.stage !== 'held') {
    return;
  }
  if (isSameSpot(held.to, held.from)) {
    leaveNow(control);
    return;
  }
  if (held.clash !== undefined) {
    const latest = control.latest.current;
    const look = lookOf(latest);
    const words = `${clashWords(held.clash, held.to, look)} ${latest.texts.moving.stays}`;
    control.said.set(words);
    finish(control, held);
    return;
  }
  if (needsQuestion(held)) {
    control.store.set({ ...held, stage: 'asked' });
    return;
  }
  control.store.set({ ...held, stage: 'put' });
  await sendOne(control, held, { choice: 'one', series: undefined, reach: undefined });
}

function undoneOf(emailState: EmailState): UndoneState {
  switch (emailState) {
    case 'none':
      return 'none';
    case 'wait':
      return 'nobody';
    case 'sent':
      return 'another';
  }
}

async function undoOutcome(latest: Latest, sent: UndoSent): Promise<Outcome<unknown>> {
  if (sent.path === '/api/v1/sessions/change') {
    return latest.actChange(sent.input);
  }
  if (sent.path === '/api/v1/appointments/move-for-client') {
    return latest.actMove(sent.input);
  }
  return latest.actSeries(sent.input);
}

function sameDone(control: Control, key: number): DoneMove | undefined {
  const current = control.done.get();
  return current?.key === key ? current : undefined;
}

async function runUndo(control: Control): Promise<void> {
  const done = control.done.get();
  if (done === undefined || done.undone !== undefined || done.isUndoing) {
    return;
  }
  const latest = control.latest.current;
  const sent = sendUndo({
    studio: latest.studio,
    held: done.held,
    series: done.series,
    newSeriesId: done.newSeriesId,
  });
  if (sent === undefined) {
    control.done.set(undefined);
    return;
  }
  control.done.set({ ...done, isUndoing: true });
  const outcome = await undoOutcome(latest, sent);
  if (outcome.type !== 'ok') {
    const words = explain(outcome, latest.language);
    control.refusal.set(words);
    control.said.set(words);
    if (sameDone(control, done.key) !== undefined) {
      control.done.set(undefined);
      scheduleFocus(control, done.held.session.session_id);
    }
    return;
  }
  const next: DoneMove = { ...done, isUndoing: false, undone: undoneOf(done.emailState) };
  if (sameDone(control, done.key) !== undefined) {
    control.done.set(next);
    control.said.set(doneWords(next, lookOf(latest), false));
  }
  scheduleFocus(control, done.held.session.session_id, true);
}

function emailsSentNow(control: Control, key: number): void {
  const done = sameDone(control, key);
  if (done === undefined || done.undone !== undefined || done.emailState !== 'wait') {
    return;
  }
  const next: DoneMove = { ...done, emailState: 'sent' };
  control.done.set(next);
  control.said.set(doneWords(next, lookOf(control.latest.current), true));
}

function dismissDoneNow(control: Control, key: number): void {
  const done = sameDone(control, key);
  if (done !== undefined) {
    control.done.set(undefined);
    scheduleFocus(control, done.held.session.session_id);
  }
}

function makeMoving(control: Control): Moving {
  return {
    store: control.store,
    said: control.said,
    refusal: control.refusal,
    done: control.done,
    reachOf: (session) => canReach(session, control.latest.current),
    targetsFor: (session, columns) => targetsAt(session, columns, control.latest.current),
    lift: (session, by) => {
      if (control.store.get() !== undefined) {
        return false;
      }
      return liftNow(control, session, by);
    },
    moveTo: (spot) => {
      moveNow(control, spot);
    },
    step: (step, targets) => {
      stepNow(control, step, targets);
    },
    putDown: () => {
      void putDownNow(control);
    },
    answer: (answer) => {
      void runAnswer(control, answer);
    },
    leave: () => {
      leaveNow(control);
    },
    undo: () => {
      void runUndo(control);
    },
    emailsSent: (key) => {
      emailsSentNow(control, key);
    },
    dismissDone: (key) => {
      dismissDoneNow(control, key);
    },
    nameOf: (serviceId) => control.latest.current.nameOf(serviceId),
    nameOfOption: (id) => control.latest.current.nameOfOption(id),
  };
}

/** Keeps what is held in one stable object, so that the calendar keeps its functions between draws. */
export function useMoving(props: MovingInput): Moving {
  const { now } = usePlatform();
  const me = useMe();
  const isOwn = useIsOwn();
  const { options, nameOf: nameOfOption } = useOfficeOptions();
  const { nameOf } = useOffer();
  const messages = useMessages();
  const language = useLanguage();
  const change = useAct('/api/v1/sessions/change');
  const move = useAct('/api/v1/appointments/move-for-client');
  const seriesChange = useAct('/api/v1/series/change');
  const [store] = useState(() => makeStore<Held | undefined>(undefined));
  const [said] = useState(() => makeStore(''));
  const [refusal] = useState(() => makeStore<string | undefined>(undefined));
  const [done] = useState(() => makeStore<DoneMove | undefined>(undefined));
  const focusTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const values: Latest = {
    ...props,
    me,
    isOwn,
    options,
    nameOf,
    nameOfOption,
    texts: messages.calendarPage,
    language,
    now,
    actChange: change.act,
    actMove: move.act,
    actSeries: seriesChange.act,
  };
  const latest = useRef<Latest>(values);
  useEffect(() => {
    latest.current = values;
  });
  useEffect(
    () => () => {
      if (focusTimer.current !== undefined) {
        clearTimeout(focusTimer.current);
      }
    },
    [],
  );
  const studioId = props.studio.studio_id;
  useEffect(() => {
    done.set(undefined);
  }, [studioId, done]);
  const control = useMemo(
    () => ({ store, said, refusal, done, latest, focusTimer, nextDoneKey: 0 }),
    [store, said, refusal, done, latest, focusTimer],
  );
  return useMemo(() => makeMoving(control), [control]);
}

/** Lifts a session for Space, or says that it could not lift it. */
export function liftWithSpace(moving: Moving, sessions: readonly Session[], id: string): boolean {
  const session = sessions.find((one) => one.session_id === id);
  if (session === undefined) {
    return false;
  }
  return moving.lift(session, 'keys');
}
