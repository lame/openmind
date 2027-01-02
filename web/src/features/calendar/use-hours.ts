import { type RefObject, useEffect, useMemo, useRef, useState } from 'react';
import type { Failure, Outcome, ReadAnswer } from '../../api/client.ts';
import { type Acting, type Reading, useAct, useRead } from '../../api/hooks.ts';
import type { Clash } from '../../domain/clashes.ts';
import { dayIn, placeInWeek } from '../../domain/days.ts';
import { clockAt, type Spot, type Target } from '../../domain/moving.ts';
import {
  blockAt,
  countsOn,
  freeOn,
  type FreeBlock,
  type HoursChange,
  isSameHours,
  withHours,
} from '../../domain/free-hours.ts';
import type { OpenLine } from '../../domain/open-hours.ts';
import { monthDayText, shortDayText, spanText } from '../../domain/short-times.ts';
import { explain } from '../../i18n/explain.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { AppLanguage, Messages } from '../../i18n/messages.ts';
import { hourLine, openLine } from '../../parts/open-lines.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS } from '../../parts/plan-fields.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { focusStop } from './focus-stop.ts';
import { type Lifted, makeStore, type Reach, type Store } from './held.ts';
import {
  finish,
  makeMover,
  type Mover,
  type MoverControl,
  type MoverJob,
  scheduleFocus,
} from './mover.ts';
import { dayBeside } from './shown-days.ts';

/** A free block that someone picked up. */
export interface HeldHours extends Lifted {
  readonly block: FreeBlock;
}

/** A change of hours that went through, for the line that says it and can put it back. */
export interface DoneHours {
  readonly key: number;
  readonly before: readonly OpenLine[];
  readonly after: readonly OpenLine[];
  readonly summary: string;
  /** The stop of the block before the change, and of the one after it, for the focus. */
  readonly stopBefore: string;
  readonly stopAfter: string;
  readonly isUndoing: boolean;
  readonly undone: boolean;
}

/** What the hours grid can do while it moves or changes free blocks. */
export interface HoursMoving extends Mover {
  readonly store: Store<HeldHours | undefined>;
  readonly done: Store<DoneHours | undefined>;
  readonly undo: () => void;
  readonly dismissDone: (key: number) => void;
}

export type WriteKind = 'ok' | 'gone' | 'changed' | 'refused';

export interface WriteResult {
  readonly kind: WriteKind;
  readonly lines: readonly OpenLine[];
}

export interface HoursState {
  readonly moving: HoursMoving;
  readonly busy: boolean;
  readonly lines: readonly OpenLine[];
  readonly version: number;
  readonly isRead: boolean;
  readonly reading: Reading<ReadAnswer<'/api/v1/appointments/hours'>>;
  readonly write: (change: HoursChange) => Promise<WriteResult>;
}

interface HoursInput {
  readonly studio: Studio;
  readonly personId: string;
  readonly name: string;
  readonly days: readonly string[];
  readonly day: string;
  readonly isNarrow: boolean;
  readonly go: (change: { readonly day: string }) => void;
}

interface Latest extends HoursInput {
  readonly lines: readonly OpenLine[];
  readonly version: number;
  readonly isRead: boolean;
  readonly today: string;
  readonly texts: Messages['calendarPage'];
  readonly messages: Messages;
  readonly language: AppLanguage;
  readonly act: Acting<'/api/v1/appointments/hours/set'>['act'];
}

interface Control extends MoverControl<HeldHours> {
  readonly done: Store<DoneHours | undefined>;
  readonly latest: RefObject<Latest>;
  readonly sending: RefObject<boolean>;
  nextDoneKey: number;
}

interface Run {
  readonly control: Control;
  readonly job: MoverJob<HeldHours>;
}

const EMPTY: readonly OpenLine[] = [];
const STOP = /^free:(\d{4}-\d{2}-\d{2}):(\d+)$/;

export const blockStopId = (day: string, from: number): string => `free:${day}:${from}`;

function parseStop(id: string): { readonly day: string; readonly from: number } | undefined {
  const match = STOP.exec(id);
  if (match === null) {
    return undefined;
  }
  const day = match[1];
  const from = Number(match[2]);
  return day === undefined || !Number.isSafeInteger(from) ? undefined : { day, from };
}

function blockOfStop(lines: readonly OpenLine[], id: string): FreeBlock | undefined {
  const at = parseStop(id);
  if (at === undefined) {
    return undefined;
  }
  return freeOn(lines, at.day).find((block) => block.from === at.from);
}

const spotOfBlock = (block: FreeBlock): Spot => ({
  day: block.day,
  start: block.from,
  minutes: block.to - block.from,
  who: null,
  room: null,
});

/** What can be done with a block, once it is there. */
export function reachOfBlock(block: FreeBlock, today: string): Reach {
  return block.counts === 'only' && block.day < today ? 'none' : 'all';
}

function reachOf(latest: Latest, id: string, sending: boolean): Reach {
  if (sending || !latest.isRead) {
    return 'none';
  }
  const block = blockOfStop(latest.lines, id);
  return block === undefined ? 'none' : reachOfBlock(block, latest.today);
}

function heldOf(latest: Latest, id: string, by: 'pointer' | 'keys'): HeldHours | undefined {
  if (reachOf(latest, id, false) === 'none') {
    return undefined;
  }
  const block = blockOfStop(latest.lines, id);
  if (block === undefined) {
    return undefined;
  }
  const spot = spotOfBlock(block);
  return { id, block, from: spot, to: spot, by, clash: undefined, stage: 'held' };
}

const clashAt = (spot: Spot, held: HeldHours, today: string): Clash | undefined =>
  held.block.counts === 'only' && spot.day < today ? { kind: 'past' } : undefined;

const placeWords = (spot: Spot, language: string): string =>
  `${shortDayText(spot.day, language)}, ${spanText(clockAt(spot.start), spot.minutes, language)}`;

function hoursJob(control: Control, put: (held: HeldHours) => void): MoverJob<HeldHours> {
  const latestNow = (): Latest => control.latest.current;
  return {
    find: (id, by) => (control.sending.current ? undefined : heldOf(latestNow(), id, by)),
    reachAt: (id) => reachOf(latestNow(), id, control.sending.current),
    spotAt: (id) => {
      const block = blockOfStop(latestNow().lines, id);
      return block === undefined ? undefined : spotOfBlock(block);
    },
    targetsFor: (_held, columns) => columns.map((column): Target => ({ day: column.day })),
    clashAt: (spot, held) => clashAt(spot, held, latestNow().today),
    canLengthen: () => true,
    liftedWords: () => latestNow().texts.moving.lifted(latestNow().texts.hours.title),
    placeWords: (spot) => placeWords(spot, latestNow().language),
    clashWords: () => latestNow().texts.moving.past,
    outsideWords: () => undefined,
    staysWords: () => latestNow().texts.moving.stays,
    get days() {
      return latestNow().days;
    },
    goBeside: (by) => {
      const latest = latestNow();
      latest.go({ day: dayBeside('week', latest.day, by, latest.isNarrow) });
    },
    focusStop,
    put,
  };
}

const stillThere = (lines: readonly OpenLine[], was: FreeBlock): boolean =>
  freeOn(lines, was.day).some((block) => block.from === was.from && block.to === was.to);

const isChanged = (outcome: Failure): boolean =>
  outcome.type === 'problem' && outcome.problem.code === 'changed_meanwhile';

const refusalWords = (outcome: Failure, latest: Latest): string =>
  isChanged(outcome) ? latest.texts.hours.changed : explain(outcome, latest.language);

function whenWords(day: string, counts: FreeBlock['counts'], latest: Latest): string {
  if (counts === 'every') {
    const weekday = DAYS[placeInWeek(day)];
    return weekday === undefined ? '' : latest.messages.bookingPage.every[weekday];
  }
  return latest.texts.hours.only(monthDayText(day, latest.language));
}

function daysNote(change: HoursChange, after: readonly OpenLine[], latest: Latest): string {
  if (change.counts !== 'every' || change.now === undefined) {
    return '';
  }
  const how = countsOn(after, change.now);
  if (how === 'all') {
    return '';
  }
  const day = monthDayText(change.now.day, latest.language);
  return how === 'none' ? latest.texts.hours.notOn(day) : latest.texts.hours.partlyOn(day);
}

function summaryOf(change: HoursChange, after: readonly OpenLine[], latest: Latest): string {
  const day = change.now?.day ?? change.was?.day;
  const span =
    change.now === undefined
      ? change.was === undefined
        ? undefined
        : { from: change.was.from, to: change.was.to }
      : { from: change.now.from, to: change.now.to };
  if (day === undefined || span === undefined) {
    return '';
  }
  const when = whenWords(day, change.counts, latest);
  const time = spanText(clockAt(span.from), span.to - span.from, latest.language);
  const said =
    change.now === undefined
      ? latest.texts.hours.saidNotFree(when, time, latest.name)
      : latest.texts.hours.saidFree(when, time, latest.name);
  const note = daysNote(change, after, latest);
  return note === '' ? said : `${said} ${note}`;
}

const stopFor = (lines: readonly OpenLine[], day: string, from: number): string => {
  const block = blockAt(lines, day, from);
  return block === undefined ? '' : blockStopId(block.day, block.from);
};

/** The stop of the block that stands where the change left it, or the grid when none. */
export function stopAfterChange(lines: readonly OpenLine[], change: HoursChange): string {
  if (change.now !== undefined) {
    return stopFor(lines, change.now.day, change.now.from);
  }
  return change.was === undefined ? '' : stopFor(lines, change.was.day, change.was.from);
}

interface DoneInput {
  readonly control: Control;
  readonly latest: Latest;
  readonly change: HoursChange;
  readonly before: readonly OpenLine[];
  readonly after: readonly OpenLine[];
}

function recordDone(input: DoneInput): void {
  const { control, latest, change, before, after } = input;
  control.nextDoneKey += 1;
  const summary = summaryOf(change, after, latest);
  const { was } = change;
  control.done.set({
    key: control.nextDoneKey,
    before,
    after,
    summary,
    stopBefore: was === undefined ? '' : stopFor(before, was.day, was.from),
    stopAfter: stopAfterChange(after, change),
    isUndoing: false,
    undone: false,
  });
  control.said.set(`${summary} ${latest.texts.moving.undo}`);
}

async function sendHours(control: Control, lines: readonly OpenLine[]): Promise<Outcome<unknown>> {
  const latest = control.latest.current;
  control.sending.current = true;
  const outcome = await latest.act({
    studio_id: latest.studio.studio_id,
    person_id: latest.personId,
    hours: lines.map(hourLine),
    version: latest.version,
  });
  control.sending.current = false;
  return outcome;
}

async function writeChange(control: Control, change: HoursChange): Promise<WriteResult> {
  const latest = control.latest.current;
  if (control.sending.current) {
    return { kind: 'refused', lines: latest.lines };
  }
  control.refusal.set(undefined);
  if (change.was !== undefined && !stillThere(latest.lines, change.was)) {
    control.refusal.set(latest.texts.hours.changed);
    control.said.set(latest.texts.hours.changed);
    return { kind: 'gone', lines: latest.lines };
  }
  const next = withHours(latest.lines, change);
  const outcome = await sendHours(control, next);
  if (outcome.type === 'ok') {
    recordDone({ control, latest, change, before: latest.lines, after: next });
    return { kind: 'ok', lines: next };
  }
  const words = refusalWords(outcome, latest);
  control.refusal.set(words);
  control.said.set(words);
  return { kind: isChanged(outcome) ? 'changed' : 'refused', lines: latest.lines };
}

function sameDone(control: Control, key: number): DoneHours | undefined {
  const current = control.done.get();
  return current?.key === key ? current : undefined;
}

async function undoNow(control: Control, job: MoverJob<HeldHours>): Promise<void> {
  if (control.sending.current) {
    return;
  }
  const done = control.done.get();
  if (done === undefined || done.undone || done.isUndoing) {
    return;
  }
  const latest = control.latest.current;
  control.refusal.set(undefined);
  if (!isSameHours(latest.lines, done.after, latest.today)) {
    control.refusal.set(latest.texts.hours.changed);
    control.said.set(latest.texts.hours.changed);
    control.done.set(undefined);
    return;
  }
  control.done.set({ ...done, isUndoing: true });
  const outcome = await sendHours(control, done.before);
  if (outcome.type === 'ok') {
    const current = sameDone(control, done.key);
    if (current !== undefined) {
      control.done.set({ ...current, isUndoing: false, undone: true });
      control.said.set(latest.texts.moving.putBack);
    }
    scheduleFocus(control, job, done.stopBefore, true);
    return;
  }
  const words = refusalWords(outcome, latest);
  control.refusal.set(words);
  control.said.set(words);
  if (sameDone(control, done.key) !== undefined) {
    control.done.set(undefined);
  }
}

function dismissDoneNow(control: Control, job: MoverJob<HeldHours>, key: number): void {
  const done = sameDone(control, key);
  if (done !== undefined) {
    control.done.set(undefined);
    scheduleFocus(control, job, done.undone ? done.stopBefore : done.stopAfter);
  }
}

function makeMoving(control: Control, job: MoverJob<HeldHours>): HoursMoving {
  return {
    ...makeMover(control, job),
    store: control.store,
    done: control.done,
    undo: () => {
      void undoNow(control, job);
    },
    dismissDone: (key) => {
      dismissDoneNow(control, job, key);
    },
  };
}

function putHeld(control: Control, job: MoverJob<HeldHours>, held: HeldHours): void {
  control.store.set({ ...held, stage: 'put' });
  const change: HoursChange = {
    was: held.block,
    now: {
      day: held.to.day,
      from: held.to.start,
      to: held.to.start + held.to.minutes,
    },
    counts: held.block.counts,
  };
  void (async () => {
    const result = await writeChange(control, change);
    if (result.kind === 'ok') {
      control.store.set(undefined);
      scheduleFocus(control, job, stopAfterChange(result.lines, change));
      return;
    }
    finish(control, job, held);
  })();
}

function makeRun(control: Control): Run {
  const run: Run = {
    control,
    job: hoursJob(control, (held) => {
      putHeld(run.control, run.job, held);
    }),
  };
  return run;
}

function useHoursRead(
  studioId: string,
  personId: string,
): {
  readonly isRead: boolean;
  readonly lines: readonly OpenLine[];
  readonly version: number;
  readonly reading: Reading<ReadAnswer<'/api/v1/appointments/hours'>>;
} {
  const reading = useRead('/api/v1/appointments/hours', {
    studio_id: studioId,
    person_id: personId,
  });
  const outcome = reading.outcome;
  const values = useMemo(() => {
    if (outcome?.type !== 'ok') {
      return { isRead: false, lines: EMPTY, version: 0 };
    }
    return {
      isRead: true,
      lines: outcome.value.hours.map(openLine),
      version: outcome.value.hours_version,
    };
  }, [outcome]);
  return { ...values, reading };
}

function useFocusCleanup(timer: RefObject<ReturnType<typeof setTimeout> | undefined>): void {
  useEffect(
    () => () => {
      if (timer.current !== undefined) {
        clearTimeout(timer.current);
      }
    },
    [timer],
  );
}

interface ClearStores {
  readonly done: Store<DoneHours | undefined>;
  readonly store: Store<HeldHours | undefined>;
  readonly said: Store<string>;
  readonly refusal: Store<string | undefined>;
}

function useClearStores(studioId: string, personId: string, stores: ClearStores): void {
  const { done, store, said, refusal } = stores;
  useEffect(() => {
    done.set(undefined);
    store.set(undefined);
    said.set('');
    refusal.set(undefined);
  }, [studioId, personId, done, store, said, refusal]);
}

/** Keeps the free hours that are read, what is done with them, and the block that is held. */
export function useHours(input: HoursInput): HoursState {
  const { now } = usePlatform();
  const messages = useMessages();
  const language = useLanguage();
  const act = useAct('/api/v1/appointments/hours/set');
  const studioId = input.studio.studio_id;
  const { isRead, lines, version, reading } = useHoursRead(studioId, input.personId);
  const today = dayIn(input.studio.time_zone, now());
  const [store] = useState(() => makeStore<HeldHours | undefined>(undefined));
  const [said] = useState(() => makeStore(''));
  const [refusal] = useState(() => makeStore<string | undefined>(undefined));
  const [done] = useState(() => makeStore<DoneHours | undefined>(undefined));
  const focusTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const sending = useRef(false);
  const values: Latest = {
    ...input,
    lines,
    version,
    isRead,
    today,
    texts: messages.calendarPage,
    messages,
    language,
    act: act.act,
  };
  const latest = useRef<Latest>(values);
  useEffect(() => {
    latest.current = values;
  });
  useFocusCleanup(focusTimer);
  useClearStores(studioId, input.personId, { done, store, said, refusal });
  const control = useMemo<Control>(
    () => ({ store, said, refusal, done, latest, sending, focusTimer, nextDoneKey: 0 }),
    [store, said, refusal, done, focusTimer],
  );
  const run = useMemo(() => makeRun(control), [control]);
  const moving = useMemo(() => makeMoving(run.control, run.job), [run]);
  return useMemo(
    () => ({
      moving,
      busy: act.busy,
      lines,
      version,
      isRead,
      reading,
      write: (change) => writeChange(run.control, change),
    }),
    [moving, act.busy, lines, version, isRead, reading],
  );
}
