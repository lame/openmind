import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import type { Failure, Outcome, Schemas } from '../../api/client.ts';
import type { Acting } from '../../api/hooks.ts';
import { useAct } from '../../api/hooks.ts';
import { type Clash, clashOf } from '../../domain/clashes.ts';
import { momentOn, onClock } from '../../domain/days.ts';
import { clockAt, emailsWait, type Spot, type Target } from '../../domain/moving.ts';
import type { OpenLine } from '../../domain/open-hours.ts';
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
  useHeldPart,
} from './held.ts';
import {
  finish,
  liftNow,
  makeMover,
  type Mover,
  type MoverControl,
  type MoverJob,
  scheduleFocus,
} from './mover.ts';
import { type ClashLook, clashWords, doneWords, placeWords, sessionName } from './moving-text.ts';
import { useIsOwn } from './own.ts';
import type { CalendarPlace, View } from './place.ts';
import { takenOf, targetOfColumn } from './plan-values.ts';
import { needsQuestion, sendMove, sendUndo, seriesInput, type UndoSent } from './send-move.ts';
import { dayBeside } from './shown-days.ts';
import { outsideHoursWords, useTeacherHours } from './use-teacher-hours.ts';

type Series = Schemas['SeriesInfo'];

/** What the question about a move answers. */
export interface MoveAnswer {
  readonly choice: 'one' | 'series';
  readonly series: Series | undefined;
  readonly reach: Schemas['SeriesReach'] | undefined;
}

/** What the calendar can do with a session while someone picks it up and moves it. */
export interface Moving extends Mover {
  readonly store: Store<Held | undefined>;
  readonly done: Store<DoneMove | undefined>;
  readonly reachOf: (session: Session) => Reach;
  readonly lift: (session: Session, by: 'pointer' | 'keys') => boolean;
  readonly answer: (answer: MoveAnswer) => void;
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
  /** Whose hours were read, and which. Right after a step they may be of the teacher before. */
  readonly hoursOf: string | null;
  readonly teacherLines: readonly OpenLine[] | undefined;
  readonly now: () => Date;
  readonly actChange: Acting<'/api/v1/sessions/change'>['act'];
  readonly actMove: Acting<'/api/v1/appointments/move-for-client'>['act'];
  readonly actSeries: Acting<'/api/v1/series/change'>['act'];
}

interface Control extends MoverControl<Held> {
  readonly done: Store<DoneMove | undefined>;
  readonly latest: RefObject<Latest>;
  nextDoneKey: number;
}

interface SessionRun {
  readonly control: Control;
  readonly job: MoverJob<Held>;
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
    id: held.id,
    now: onClock(latest.studio.time_zone, latest.now()),
    was: held.from,
  });
}

function heldOf(session: Session, by: 'pointer' | 'keys', latest: Latest): Held | undefined {
  if (canReach(session, latest) === 'none') {
    return undefined;
  }
  const spot = spotOf(session);
  return {
    id: session.session_id,
    session,
    from: spot,
    to: spot,
    by,
    clash: undefined,
    stage: 'held',
  };
}

function liftedWordsOf(held: Held, latest: Latest): string {
  const look = lookOf(latest);
  const name = sessionName(held.session, look);
  const isFixed =
    canReach(held.session, latest) === 'place' || (latest.view === 'month' && !latest.isNarrow);
  return isFixed ? latest.texts.moving.liftedFixed(name) : latest.texts.moving.lifted(name);
}

function sessionJob(control: Control, put: (held: Held) => void): MoverJob<Held> {
  const latestNow = (): Latest => control.latest.current;
  return {
    find: (id, by) => {
      const latest = latestNow();
      const session = latest.sessions.find((one) => one.session_id === id);
      return session === undefined ? undefined : heldOf(session, by, latest);
    },
    reachAt: (id) => {
      const latest = latestNow();
      const session = latest.sessions.find((one) => one.session_id === id);
      return session === undefined ? 'none' : canReach(session, latest);
    },
    spotAt: (id) => {
      const session = latestNow().sessions.find((one) => one.session_id === id);
      return session === undefined ? undefined : spotOf(session);
    },
    targetsFor: (held, columns) => targetsAt(held.session, columns, latestNow()),
    clashAt: (spot, held) => heldClash(spot, held, latestNow()),
    canLengthen: (held) => held.session.appointment_option_id == null,
    liftedWords: (held) => liftedWordsOf(held, latestNow()),
    placeWords: (spot) => placeWords(spot, lookOf(latestNow())),
    clashWords: (clash, spot) => clashWords(clash, spot, lookOf(latestNow())),
    outsideWords: (spot, held) => {
      const latest = latestNow();
      if (held.session.appointment_option_id == null || spot.who !== latest.hoursOf) {
        return undefined;
      }
      return outsideHoursWords({
        lines: latest.teacherLines,
        spot,
        staff: latest.staff,
        texts: latest.texts.moving,
      });
    },
    staysWords: () => latestNow().texts.moving.stays,
    get days() {
      return latestNow().days;
    },
    goBeside: (by) => {
      const latest = latestNow();
      latest.go({ day: dayBeside(latest.view, latest.day, by, latest.isNarrow) });
    },
    focusStop: (id) => {
      latestNow().focusStop(id);
    },
    put,
  };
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

function recordDone(run: SessionRun, input: DoneInput): void {
  const { control } = run;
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

function refusePut(run: SessionRun, held: Held, outcome: Failure): void {
  const { control, job } = run;
  const latest = control.latest.current;
  const words = explain(outcome, latest.language);
  control.refusal.set(words);
  control.said.set(words);
  finish(control, job, held);
}

function settlePut(run: SessionRun, input: DoneInput, outcome: Outcome<unknown>): void {
  if (outcome.type !== 'ok') {
    refusePut(run, input.held, outcome);
    return;
  }
  recordDone(run, input);
  finish(run.control, run.job, input.held);
}

async function sendOne(run: SessionRun, held: Held, answer: MoveAnswer): Promise<void> {
  const latest = run.control.latest.current;
  const sent = sendMove({ studio: latest.studio, session: held.session, to: held.to });
  if (sent === undefined) {
    finish(run.control, run.job, held);
    return;
  }
  const outcome =
    sent.path === '/api/v1/sessions/change'
      ? await latest.actChange(sent.input)
      : await latest.actMove(sent.input);
  settlePut(
    run,
    { held, isSeries: false, series: undefined, newSeriesId: undefined, answer },
    outcome,
  );
}

async function sendSeries(
  run: SessionRun,
  held: Held,
  answer: MoveAnswer,
  series: Series,
): Promise<void> {
  const latest = run.control.latest.current;
  const outcome = await latest.actSeries(seriesInput(latest.studio.studio_id, held, series));
  settlePut(
    run,
    {
      held,
      isSeries: true,
      series,
      newSeriesId: outcome.type === 'ok' ? outcome.value.series_id : undefined,
      answer,
    },
    outcome,
  );
}

async function runAnswer(run: SessionRun, answer: MoveAnswer): Promise<void> {
  const { control } = run;
  const held = control.store.get();
  if (held?.stage !== 'asked') {
    return;
  }
  control.store.set({ ...held, stage: 'put' });
  if (answer.choice === 'series' && answer.series !== undefined) {
    await sendSeries(run, held, answer, answer.series);
    return;
  }
  await sendOne(run, held, answer);
}

/** Puts a session down where it now stands, asking first when someone has to know. */
function putHeld(run: SessionRun, held: Held): void {
  if (needsQuestion(held)) {
    run.control.store.set({ ...held, stage: 'asked' });
    return;
  }
  run.control.store.set({ ...held, stage: 'put' });
  void sendOne(run, held, { choice: 'one', series: undefined, reach: undefined });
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

function sameDone(run: SessionRun, key: number): DoneMove | undefined {
  const current = run.control.done.get();
  return current?.key === key ? current : undefined;
}

async function runUndo(run: SessionRun): Promise<void> {
  const { control, job } = run;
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
    if (sameDone(run, done.key) !== undefined) {
      control.done.set(undefined);
      scheduleFocus(control, job, done.held.id);
    }
    return;
  }
  const next: DoneMove = { ...done, isUndoing: false, undone: undoneOf(done.emailState) };
  if (sameDone(run, done.key) !== undefined) {
    control.done.set(next);
    control.said.set(doneWords(next, lookOf(latest), false));
  }
  scheduleFocus(control, job, done.held.id, true);
}

function emailsSentNow(run: SessionRun, key: number): void {
  const { control } = run;
  const done = sameDone(run, key);
  if (done === undefined || done.undone !== undefined || done.emailState !== 'wait') {
    return;
  }
  const next: DoneMove = { ...done, emailState: 'sent' };
  control.done.set(next);
  control.said.set(doneWords(next, lookOf(control.latest.current), true));
}

function dismissDoneNow(run: SessionRun, key: number): void {
  const { control, job } = run;
  const done = sameDone(run, key);
  if (done !== undefined) {
    control.done.set(undefined);
    scheduleFocus(control, job, done.held.id);
  }
}

function makeRun(control: Control): SessionRun {
  const run: SessionRun = {
    control,
    job: sessionJob(control, (held) => {
      putHeld(run, held);
    }),
  };
  return run;
}

function makeMoving(run: SessionRun): Moving {
  const { control, job } = run;
  const mover = makeMover(control, job);
  return {
    ...mover,
    store: control.store,
    done: control.done,
    reachOf: (session) => canReach(session, control.latest.current),
    lift: (session, by) => {
      if (control.store.get() !== undefined) {
        return false;
      }
      const held = heldOf(session, by, control.latest.current);
      return held !== undefined && liftNow(control, job, held);
    },
    answer: (answer) => {
      void runAnswer(run, answer);
    },
    undo: () => {
      void runUndo(run);
    },
    emailsSent: (key) => {
      emailsSentNow(run, key);
    },
    dismissDone: (key) => {
      dismissDoneNow(run, key);
    },
    nameOf: (serviceId) => control.latest.current.nameOf(serviceId),
    nameOfOption: (id) => control.latest.current.nameOfOption(id),
  };
}

const movingTeacher = (held: Held | undefined): string | null => {
  if (held?.by !== 'keys' || held.stage !== 'held' || held.session.appointment_option_id == null) {
    return null;
  }
  return held.to.who;
};

function useOutsideSaid(input: {
  readonly store: Store<Held | undefined>;
  readonly said: Store<string>;
  readonly latest: RefObject<Latest>;
  readonly lines: readonly OpenLine[] | undefined;
}): void {
  const { store, said, latest, lines } = input;
  useEffect(() => {
    const held = store.get();
    if (held?.stage !== 'held' || held.by !== 'keys' || held.clash !== undefined) {
      return;
    }
    const latestNow = latest.current;
    const outside =
      held.session.appointment_option_id == null
        ? undefined
        : outsideHoursWords({
            lines,
            spot: held.to,
            staff: latestNow.staff,
            texts: latestNow.texts.moving,
          });
    if (outside === undefined) {
      return;
    }
    const place = placeWords(held.to, lookOf(latestNow));
    if (said.get() === place) {
      said.set(`${place}. ${outside}`);
    }
  }, [lines, store, said, latest]);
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
  const movingWho = useHeldPart(store, movingTeacher);
  const teacherLines = useTeacherHours(props.studio, movingWho);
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
    hoursOf: movingWho,
    teacherLines,
    now,
    actChange: change.act,
    actMove: move.act,
    actSeries: seriesChange.act,
  };
  const latest = useRef<Latest>(values);
  useEffect(() => {
    latest.current = values;
  });
  useOutsideSaid({ store, said, latest, lines: teacherLines });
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
  const control = useMemo<Control>(
    () => ({ store, said, refusal, done, latest, focusTimer, nextDoneKey: 0 }),
    [store, said, refusal, done, latest, focusTimer],
  );
  const run = useMemo(() => makeRun(control), [control]);
  return useMemo(() => makeMoving(run), [run]);
}
