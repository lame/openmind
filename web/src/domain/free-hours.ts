import { placeInWeek } from './days.ts';
import { clockAt } from './moving.ts';
import { appliesOn, placed, type OpenLine } from './open-hours.ts';
import type { Span } from './side-by-side.ts';

/** Hours on one day that are free, as one block. */
export interface FreeBlock {
  readonly day: string;
  readonly from: number;
  readonly to: number;
  /** `every` when the usual week has exactly this block on this weekday, `only` when this day differs. */
  readonly counts: 'every' | 'only';
}

export type Counts = FreeBlock['counts'];

export interface HoursChange {
  /** The block as it was, when there was one. */
  readonly was: FreeBlock | undefined;
  /** Where it is from now on. Nothing takes it out. */
  readonly now: { readonly day: string; readonly from: number; readonly to: number } | undefined;
  readonly counts: Counts;
}

type LineOn = OpenLine['on'];
type NowHours = NonNullable<HoursChange['now']>;

const LAST_MINUTE = 1440;

const isPositive = (span: Span): boolean => span.to > span.from;

const liesIn = (span: Span, region: Span): boolean =>
  region.from <= span.from && span.to <= region.to;

function joinSpans(spans: readonly Span[]): readonly Span[] {
  const sorted = spans.filter(isPositive).sort((a, b) => a.from - b.from || a.to - b.to);
  const joined: Span[] = [];
  for (const one of sorted) {
    const last = joined.at(-1);
    if (last === undefined) {
      joined.push({ from: one.from, to: one.to });
    } else if (one.from <= last.to) {
      joined.splice(joined.length - 1, 1, { from: last.from, to: Math.max(last.to, one.to) });
    } else {
      joined.push({ from: one.from, to: one.to });
    }
  }
  return joined;
}

function cutOne(span: Span, cut: Span): readonly Span[] {
  if (cut.to <= span.from || span.to <= cut.from) {
    return [span];
  }
  const pieces: Span[] = [];
  if (span.from < cut.from) {
    pieces.push({ from: span.from, to: cut.from });
  }
  if (cut.to < span.to) {
    pieces.push({ from: cut.to, to: span.to });
  }
  return pieces;
}

function withoutCuts(spans: readonly Span[], cuts: readonly Span[]): readonly Span[] {
  let left = spans.filter(isPositive);
  for (const cut of cuts.filter(isPositive)) {
    left = left.flatMap((span) => cutOne(span, cut));
  }
  return left;
}

function clip(span: Span, region: Span): Span | undefined {
  const from = Math.max(span.from, region.from);
  const to = Math.min(span.to, region.to);
  return to > from ? { from, to } : undefined;
}

function intersections(spans: readonly Span[], region: Span): readonly Span[] {
  const found: Span[] = [];
  for (const span of spans) {
    const part = clip(span, region);
    if (part !== undefined) {
      found.push(part);
    }
  }
  return found;
}

const isSingleOn = (line: OpenLine, day: string): boolean =>
  line.on.type === 'only' && line.on.day === day;

const isWeeklyOpen = (line: OpenLine, weekday: number): boolean =>
  line.open && line.on.type === 'every' && line.on.weekday === weekday;

const weeklySpans = (lines: readonly OpenLine[], weekday: number): readonly Span[] =>
  joinSpans(lines.filter((line) => isWeeklyOpen(line, weekday)).map(placed));

const singleOpenSpans = (lines: readonly OpenLine[], day: string): readonly Span[] =>
  lines.filter((line) => line.open && isSingleOn(line, day)).map(placed);

/** What is open on a day, as blocks, and whether each block is the usual week. */
export function freeOn(lines: readonly OpenLine[], day: string): readonly FreeBlock[] {
  const today = lines.filter((line) => appliesOn(line, day));
  const open = joinSpans(today.filter((line) => line.open).map(placed));
  const closed = today.filter((line) => !line.open).map(placed);
  const weekly = weeklySpans(lines, placeInWeek(day));
  return withoutCuts(open, closed).map((span) => {
    const counts: Counts = weekly.some((one) => one.from === span.from && one.to === span.to)
      ? 'every'
      : 'only';
    return { day, from: span.from, to: span.to, counts };
  });
}

export function notFreeOn(lines: readonly OpenLine[], day: string, shown: Span): readonly Span[] {
  const free = freeOn(lines, day);
  return withoutCuts([shown], free);
}

export function blockAt(
  lines: readonly OpenLine[],
  day: string,
  minute: number,
): FreeBlock | undefined {
  return freeOn(lines, day).find((block) => block.from <= minute && minute < block.to);
}

const untilAt = (minute: number): string => (minute === LAST_MINUTE ? '00:00' : clockAt(minute));

const lineOf = (on: LineOn, span: Span, open: boolean): OpenLine => ({
  on,
  from: clockAt(span.from),
  until: untilAt(span.to),
  open,
});

function cutLine(line: OpenLine, cut: Span): readonly OpenLine[] {
  const one = placed(line);
  if (cut.to <= cut.from || cut.to <= one.from || one.to <= cut.from) {
    return [line];
  }
  return withoutCuts([one], [cut]).map((piece) => lineOf(line.on, piece, line.open));
}

const cutting = (
  lines: readonly OpenLine[],
  cut: Span,
  matches: (line: OpenLine) => boolean,
): readonly OpenLine[] => lines.flatMap((line) => (matches(line) ? cutLine(line, cut) : [line]));

const isWeeklyLineIn = (line: OpenLine, weekday: number, region: Span): boolean =>
  line.on.type === 'every' && line.on.weekday === weekday && liesIn(placed(line), region);

const isWeeklyOpenIn = (line: OpenLine, weekday: number, span: Span): boolean =>
  isWeeklyOpen(line, weekday) && liesIn(placed(line), span);

function isWeeklyOpenCovering(line: OpenLine, weekday: number, span: Span): boolean {
  if (!isWeeklyOpen(line, weekday)) {
    return false;
  }
  const one = placed(line);
  return one.from <= span.from && span.to <= one.to;
}

function regionAround(span: Span, usual: readonly Span[]): Span {
  let from = span.from;
  let to = span.to;
  for (const one of usual) {
    if (one.from < span.to && span.from < one.to) {
      from = Math.min(from, one.from);
      to = Math.max(to, one.to);
    }
  }
  return { from, to };
}

function takeOutForDay(lines: readonly OpenLine[], was: FreeBlock): readonly OpenLine[] {
  const span: Span = { from: was.from, to: was.to };
  const kept = cutting(lines, span, (line) => line.open && isSingleOn(line, was.day));
  const usual = weeklySpans(kept, placeInWeek(was.day));
  const closed = intersections(usual, span).map((part) =>
    lineOf({ type: 'only', day: was.day }, part, false),
  );
  return [...kept, ...closed];
}

function putInForDay(lines: readonly OpenLine[], now: NowHours): readonly OpenLine[] {
  const span: Span = { from: now.from, to: now.to };
  const closedCut = cutting(lines, span, (line) => !line.open && isSingleOn(line, now.day));
  const covered = [
    ...weeklySpans(closedCut, placeInWeek(now.day)),
    ...singleOpenSpans(closedCut, now.day),
  ];
  const added = withoutCuts([span], covered).map((part) =>
    lineOf({ type: 'only', day: now.day }, part, true),
  );
  return [...closedCut, ...added];
}

function takeOutForWeek(lines: readonly OpenLine[], was: FreeBlock): readonly OpenLine[] {
  const span: Span = { from: was.from, to: was.to };
  const weekday = placeInWeek(was.day);
  const region = regionAround(span, weeklySpans(lines, weekday));
  const before = freeOn(lines, was.day);
  const kept = withoutCuts(intersections(before, region), [span]);
  const removed = lines.filter((line) => !isWeeklyLineIn(line, weekday, region));
  const added = kept.map((part) => lineOf({ type: 'every', weekday }, part, true));
  return cutting([...removed, ...added], region, (line) => isSingleOn(line, was.day));
}

function putInForWeek(lines: readonly OpenLine[], now: NowHours): readonly OpenLine[] {
  const span: Span = { from: now.from, to: now.to };
  const weekday = placeInWeek(now.day);
  const removed = lines.filter((line) => !isWeeklyOpenIn(line, weekday, span));
  const covered = removed.some((line) => isWeeklyOpenCovering(line, weekday, span));
  const added = covered ? [] : [lineOf({ type: 'every', weekday }, span, true)];
  return cutting([...removed, ...added], span, (line) => isSingleOn(line, now.day));
}

function withOnly(lines: readonly OpenLine[], change: HoursChange): readonly OpenLine[] {
  const withoutWas = change.was === undefined ? lines : takeOutForDay(lines, change.was);
  return change.now === undefined ? withoutWas : putInForDay(withoutWas, change.now);
}

function withEvery(lines: readonly OpenLine[], change: HoursChange): readonly OpenLine[] {
  const withoutWas = change.was === undefined ? lines : takeOutForWeek(lines, change.was);
  return change.now === undefined ? withoutWas : putInForWeek(withoutWas, change.now);
}

export function withHours(lines: readonly OpenLine[], change: HoursChange): readonly OpenLine[] {
  if (change.was === undefined && change.now === undefined) {
    return lines;
  }
  return change.counts === 'only' ? withOnly(lines, change) : withEvery(lines, change);
}

const lineOnKey = (on: LineOn): string =>
  on.type === 'every' ? `every:${on.weekday}` : `only:${on.day}`;

const lineKey = (line: OpenLine): string => {
  const one = placed(line);
  const state = line.open ? 'open' : 'closed';
  return `${lineOnKey(line.on)}|${one.from}|${one.to}|${state}`;
};

function keysOf(lines: readonly OpenLine[], today: string): ReadonlySet<string> {
  const keys = new Set<string>();
  for (const line of lines) {
    if (line.on.type !== 'only' || line.on.day >= today) {
      keys.add(lineKey(line));
    }
  }
  return keys;
}

export function isSameHours(
  a: readonly OpenLine[],
  b: readonly OpenLine[],
  today: string,
): boolean {
  const keysA = keysOf(a, today);
  const keysB = keysOf(b, today);
  return keysA.size === keysB.size && [...keysA].every((key) => keysB.has(key));
}
