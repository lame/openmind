import type { Issue, Pull } from './github.ts';
import type { Check, Plan, PlanEpic } from './plan.ts';

/** The state of a piece of work on the board. */
export type State = 'done' | 'review' | 'building' | 'waiting' | 'decision' | 'todo' | 'dropped';

/** One row of the timeline, for an issue or a pull request. */
export interface Item {
  readonly kind: 'issue' | 'pull';
  readonly number: number;
  readonly title: string;
  readonly url: string;
  readonly state: State;
  readonly v01: boolean;
  readonly start: string;
  readonly end: string | null;
  readonly opened: string;
  readonly estimated: boolean;
  readonly pulls: readonly number[];
}

/** A stretch of time in which work happened. */
export interface Span {
  readonly start: string;
  readonly end: string | null;
}

/** One epic in the timeline, with its rows and its worked spans. */
export interface EpicRow {
  readonly n: number;
  readonly name: string;
  readonly goal: string;
  readonly state: string;
  readonly when: string;
  readonly inV01: boolean;
  readonly issue: number;
  readonly url: string;
  readonly worked: readonly Span[];
  readonly items: readonly Item[];
}

/** One issue of a check, with the state it has now. */
export interface CheckLink {
  readonly number: number;
  readonly url: string;
  readonly title: string;
  readonly state: State;
}

/** One question of the finish line, with links to its issues. */
export interface CheckRow extends Check {
  readonly links: readonly CheckLink[];
}

/** One thing that was finished, opened or is being worked on. The page picks the last day. */
export interface Piece {
  readonly kind: 'issue' | 'pull';
  readonly number: number;
  readonly title: string;
  readonly url: string;
  readonly at: string;
  readonly v01: boolean;
  readonly epic: string | null;
}

/** One thing being worked on now. */
export interface ActivePiece extends Piece {
  readonly state: 'building' | 'review';
  readonly pulls: readonly number[];
  readonly checks: readonly number[];
}

/** Everything the page shows, at one time. */
export interface Board {
  readonly repo: string;
  readonly readAt: string;
  readonly percent: number;
  readonly built: number;
  readonly proven: number;
  readonly total: number;
  readonly checks: readonly CheckRow[];
  readonly pieces: { readonly done: number; readonly total: number };
  readonly merged: number;
  readonly medianHours: number | null;
  /** Nine of ten pull requests were merged within this time. The estimates use it. */
  readonly likelyHours: number | null;
  readonly epics: readonly EpicRow[];
  readonly others: readonly Item[];
  readonly problems: readonly string[];
  readonly finished: readonly Piece[];
  readonly opened: readonly Piece[];
  readonly active: readonly ActivePiece[];
  readonly started: readonly Piece[];
  readonly pointsNext: number;
}

/** What the board is made from. */
export interface Source {
  readonly repo: string;
  readonly plan: Plan;
  readonly issues: readonly Issue[];
  readonly pulls: readonly Pull[];
}

interface Context {
  readonly repo: string;
  readonly allIssues: readonly Issue[];
  readonly usableIssues: readonly Issue[];
  readonly pulls: readonly Pull[];
  readonly hasLikely: boolean;
}

const WORD = /[A-Za-z0-9_/-]/;

const HOUR_MS = 3_600_000;

function time(iso: string): number {
  return Date.parse(iso);
}

function isWordChar(char: string): boolean {
  return char !== '' && WORD.test(char);
}

function containsWord(text: string, word: string): boolean {
  if (word === '') {
    return false;
  }
  let from = 0;
  while (from <= text.length) {
    const at = text.indexOf(word, from);
    if (at === -1) {
      return false;
    }
    const before = at === 0 ? '' : (text[at - 1] ?? '');
    const after = text[at + word.length] ?? '';
    if (!isWordChar(before) && !isWordChar(after)) {
      return true;
    }
    from = at + 1;
  }
  return false;
}

function pullBelongsTo(pull: Pull, issue: Issue): boolean {
  if (pull.closes.includes(issue.number)) {
    return true;
  }
  return pull.state === 'open' && issue.trusted && containsWord(issue.body, pull.branch);
}

function pullNamesIssue(pull: Pull, issue: Issue): boolean {
  if (pull.closes.includes(issue.number)) {
    return true;
  }
  return issue.trusted && containsWord(issue.body, pull.branch);
}

function belongingPulls(issue: Issue, pulls: readonly Pull[]): readonly Pull[] {
  return pulls.filter((pull) => pullBelongsTo(pull, issue));
}

function openPullsFor(issue: Issue, pulls: readonly Pull[]): readonly Pull[] {
  return pulls.filter((pull) => pull.state === 'open' && pullBelongsTo(pull, issue));
}

function issueState(issue: Issue, openPulls: readonly Pull[]): State {
  if (issue.closed) {
    return 'done';
  }
  if (openPulls.length > 0 || issue.labels.includes('in progress')) {
    const allReady = openPulls.length > 0 && openPulls.every((pull) => !pull.draft);
    return allReady ? 'review' : 'building';
  }
  if (issue.labels.includes('needs a decision')) {
    return 'decision';
  }
  if (issue.labels.includes('waiting')) {
    return 'waiting';
  }
  return 'todo';
}

function earliest(values: readonly string[]): string {
  let best = values[0] ?? '';
  for (const value of values) {
    if (time(value) < time(best)) {
      best = value;
    }
  }
  return best;
}

function isEstimated(issue: Issue, state: State, v01: boolean, ctx: Context): boolean {
  if (!ctx.hasLikely || !v01 || issue.closed) {
    return false;
  }
  return state === 'building' || state === 'review' || state === 'todo';
}

function issueStart(issue: Issue, belonging: readonly Pull[]): string {
  const starts: string[] = [];
  if (issue.started !== null) {
    starts.push(issue.started);
  }
  for (const pull of belonging) {
    starts.push(pull.opened);
  }
  const raw = starts.length === 0 ? issue.opened : earliest(starts);
  const end = issue.closedAt;
  return end !== null && time(end) < time(raw) ? end : raw;
}

function issueItem(issue: Issue, ctx: Context): Item {
  const belonging = belongingPulls(issue, ctx.pulls);
  const openPulls = belonging.filter((pull) => pull.state === 'open');
  const state = issueState(issue, openPulls);
  const start = issueStart(issue, belonging);
  const end = issue.closedAt;
  const v01 = issue.milestone === 'v0.1';
  return {
    kind: 'issue',
    number: issue.number,
    title: issue.title,
    url: issue.url,
    state,
    v01,
    start,
    end,
    opened: issue.opened,
    estimated: isEstimated(issue, state, v01, ctx),
    pulls: belonging.map((pull) => pull.number).sort((a, b) => a - b),
  };
}

function pullItem(pull: Pull, state: State): Item {
  return {
    kind: 'pull',
    number: pull.number,
    title: pull.title,
    url: pull.url,
    state,
    v01: false,
    start: pull.opened,
    end: pull.mergedAt,
    opened: pull.opened,
    estimated: false,
    pulls: [],
  };
}

function sortItems(items: readonly Item[]): readonly Item[] {
  return [...items].sort((a, b) => time(a.start) - time(b.start) || a.number - b.number);
}

function newestFirst(items: readonly Item[]): readonly Item[] {
  return [...items].sort((a, b) => time(b.start) - time(a.start) || b.number - a.number);
}

function endTime(end: string | null): number {
  return end === null ? Number.POSITIVE_INFINITY : time(end);
}

function compareEnds(a: string | null, b: string | null): number {
  if (a === b) {
    return 0;
  }
  if (a === null) {
    return 1;
  }
  if (b === null) {
    return -1;
  }
  return time(a) - time(b);
}

function joinSpans(spans: readonly Span[]): readonly Span[] {
  const sorted = [...spans].sort(
    (a, b) => time(a.start) - time(b.start) || compareEnds(a.end, b.end),
  );
  const result: Span[] = [];
  for (const span of sorted) {
    const last = result[result.length - 1];
    if (last === undefined || time(span.start) > endTime(last.end)) {
      result.push({ start: span.start, end: span.end });
    } else if (last.end !== null && (span.end === null || time(span.end) > time(last.end))) {
      result[result.length - 1] = { start: last.start, end: span.end };
    }
  }
  return result;
}

function workedSpans(items: readonly Item[]): readonly Span[] {
  const spans: Span[] = [];
  for (const item of items) {
    if (item.state === 'done') {
      spans.push({ start: item.start, end: item.end });
    } else if (item.state === 'building' || item.state === 'review') {
      spans.push({ start: item.start, end: null });
    }
  }
  return joinSpans(spans);
}

function epicIndex(issue: Issue, epics: readonly PlanEpic[]): number {
  if (issue.parent !== null) {
    const byParent = epics.findIndex((epic) => epic.issue === issue.parent);
    if (byParent !== -1) {
      return byParent;
    }
  }
  return epics.findIndex((epic) => epic.issues.includes(issue.number));
}

function epicUrl(epic: PlanEpic, ctx: Context): string {
  const found = ctx.allIssues.find((issue) => issue.number === epic.issue);
  return found?.url ?? `https://github.com/${ctx.repo}/issues/${epic.issue}`;
}

function epicRow(epic: PlanEpic, assigned: readonly Item[], ctx: Context): EpicRow {
  const planned = ctx.pulls.filter(
    (pull) => pull.state === 'merged' && epic.pulls.includes(pull.number),
  );
  const items = [
    ...sortItems(assigned.filter((item) => item.v01)),
    ...sortItems(assigned.filter((item) => !item.v01)),
    ...sortItems(planned.map((pull) => pullItem(pull, 'done'))),
  ];
  return {
    n: epic.n,
    name: epic.name,
    goal: epic.goal,
    state: epic.state,
    when: epic.when,
    inV01: epic.inV01,
    issue: epic.issue,
    url: epicUrl(epic, ctx),
    worked: workedSpans(items),
    items,
  };
}

function addItemPulls(named: Set<number>, items: readonly Item[]): void {
  for (const item of items) {
    for (const number of item.pulls) {
      named.add(number);
    }
  }
}

function namedPulls(
  epics: readonly PlanEpic[],
  groups: readonly (readonly Item[])[],
  unassigned: readonly Item[],
): Set<number> {
  const named = new Set<number>();
  for (const epic of epics) {
    for (const number of epic.pulls) {
      named.add(number);
    }
  }
  for (const group of groups) {
    addItemPulls(named, group);
  }
  addItemPulls(named, unassigned);
  return named;
}

function ownsOpenPull(issue: Issue): boolean {
  return !issue.closed && !issue.labels.includes('epic');
}

function makeOthers(
  epics: readonly PlanEpic[],
  unassigned: readonly Item[],
  groups: readonly (readonly Item[])[],
  ctx: Context,
): readonly Item[] {
  const named = namedPulls(epics, groups, unassigned);
  const others: Item[] = [...unassigned];
  for (const pull of ctx.pulls) {
    if (pull.state === 'open') {
      const belongs = ctx.usableIssues.some(
        (issue) => ownsOpenPull(issue) && pullBelongsTo(pull, issue),
      );
      if (!belongs) {
        others.push(pullItem(pull, pull.draft ? 'building' : 'review'));
      }
    } else if (!named.has(pull.number)) {
      others.push(pullItem(pull, 'done'));
    }
  }
  return newestFirst(others);
}

function issueItems(ctx: Context): readonly { readonly issue: Issue; readonly item: Item }[] {
  return ctx.usableIssues
    .filter((issue) => !issue.labels.includes('epic'))
    .map((issue) => ({ issue, item: issueItem(issue, ctx) }));
}

function makeEpics(
  epics: readonly PlanEpic[],
  ctx: Context,
): { readonly epics: readonly EpicRow[]; readonly others: readonly Item[] } {
  const groups: Item[][] = epics.map(() => []);
  const unassigned: Item[] = [];
  for (const { issue, item } of issueItems(ctx)) {
    const at = epicIndex(issue, epics);
    const group = groups[at];
    if (at === -1 || group === undefined) {
      unassigned.push(item);
    } else {
      group.push(item);
    }
  }
  return {
    epics: epics.map((epic, at) => epicRow(epic, groups[at] ?? [], ctx)),
    others: makeOthers(epics, unassigned, groups, ctx),
  };
}

function checkRow(
  check: Check,
  byNumber: ReadonlyMap<number, Issue>,
  ctx: Context,
  problems: string[],
): CheckRow {
  const links: CheckLink[] = [];
  for (const number of check.issues) {
    const issue = byNumber.get(number);
    if (issue !== undefined) {
      const state = issue.notPlanned
        ? 'dropped'
        : issueState(issue, openPullsFor(issue, ctx.pulls));
      links.push({ number: issue.number, url: issue.url, title: issue.title, state });
    }
  }
  const allClosed =
    check.issues.length > 0 &&
    check.issues.every((number) => {
      const issue = byNumber.get(number);
      return issue !== undefined && issue.closed && !issue.notPlanned;
    });
  if (!check.proven && allClosed) {
    problems.push(
      `All issues of check ${check.n} are closed, but the plan does not answer it with Yes.`,
    );
  }
  return { ...check, links };
}

function mergeTimes(pulls: readonly Pull[]): readonly number[] {
  const durations: number[] = [];
  for (const pull of pulls) {
    if (pull.state === 'merged' && pull.mergedAt !== null) {
      durations.push(time(pull.mergedAt) - time(pull.opened));
    }
  }
  return durations.sort((a, b) => a - b);
}

function hours(ms: number | null): number | null {
  return ms === null ? null : Math.round((ms / HOUR_MS) * 10) / 10;
}

function medianOf(durations: readonly number[]): number | null {
  if (durations.length === 0) {
    return null;
  }
  const middle = Math.floor(durations.length / 2);
  if (durations.length % 2 === 1) {
    return durations[middle] ?? null;
  }
  const low = durations[middle - 1] ?? 0;
  const high = durations[middle] ?? 0;
  return (low + high) / 2;
}

function keptPulls(pulls: readonly Pull[]): readonly Pull[] {
  return pulls.filter(
    (pull) => pull.state === 'merged' || (pull.state === 'open' && !pull.outside),
  );
}

function makeContext(source: Source, hasLikely: boolean): Context {
  return {
    repo: source.repo,
    allIssues: source.issues,
    usableIssues: source.issues.filter((issue) => !issue.notPlanned),
    pulls: keptPulls(source.pulls),
    hasLikely,
  };
}

function countPieces(issues: readonly Issue[]): { readonly done: number; readonly total: number } {
  const pieces = issues.filter((issue) => !issue.notPlanned && issue.milestone === 'v0.1');
  return { done: pieces.filter((issue) => issue.closed).length, total: pieces.length };
}

function batchNumbers(pulls: readonly Pull[]): ReadonlySet<number> {
  // Two limits: a batch inside a batch counts as a piece, and a batch is known only
  // by GitHub's own title of the merge commit.
  const merged = pulls.filter((pull) => pull.state === 'merged' && pull.merge !== null);
  const batches = new Set<number>();
  for (const pull of merged) {
    const merge = pull.merge;
    if (merge === null) {
      continue;
    }
    if (merge.by !== pull.number) {
      continue;
    }
    const shared = merged.some(
      (other) => other.number !== pull.number && other.merge?.commit === merge.commit,
    );
    if (shared) {
      batches.add(pull.number);
    }
  }
  return batches;
}

function issueEpicName(issue: Issue, epics: readonly PlanEpic[]): string | null {
  return epics[epicIndex(issue, epics)]?.name ?? null;
}

function finishedTogether(issue: Issue, pull: Pull): boolean {
  if (issue.closedAt === null || pull.mergedAt === null) {
    return false;
  }
  return Math.abs(time(issue.closedAt) - time(pull.mergedAt)) <= HOUR_MS;
}

function mergedPullReplacesIssue(pull: Pull, issue: Issue): boolean {
  const closedAt = issue.closedAt;
  if (closedAt === null || !finishedTogether(issue, pull)) {
    return false;
  }
  if (pull.closes.includes(issue.number)) {
    return true;
  }
  return (
    issue.trusted && containsWord(issue.body, pull.branch) && time(pull.opened) < time(closedAt)
  );
}

function mergedPullNamesIssue(pull: Pull, issue: Issue): boolean {
  if (pull.closes.includes(issue.number)) {
    return true;
  }
  if (issue.closedAt === null || pull.mergedAt === null) {
    return false;
  }
  return (
    issue.trusted &&
    containsWord(issue.body, pull.branch) &&
    finishedTogether(issue, pull) &&
    time(pull.opened) < time(issue.closedAt)
  );
}

function pullEpicName(
  pull: Pull,
  epics: readonly PlanEpic[],
  issues: readonly Issue[],
): string | null {
  const planned = epics.find((epic) => epic.pulls.includes(pull.number));
  if (planned !== undefined) {
    return planned.name;
  }
  for (const issue of issues) {
    if (issue.labels.includes('epic') || issue.notPlanned) {
      continue;
    }
    const matched =
      pull.state === 'merged' ? mergedPullNamesIssue(pull, issue) : pullNamesIssue(pull, issue);
    if (!matched) {
      continue;
    }
    const name = issueEpicName(issue, epics);
    if (name !== null) {
      return name;
    }
  }
  return null;
}

function issuePiece(issue: Issue, at: string, epics: readonly PlanEpic[]): Piece {
  return {
    kind: 'issue',
    number: issue.number,
    title: issue.title,
    url: issue.url,
    at,
    v01: issue.milestone === 'v0.1',
    epic: issueEpicName(issue, epics),
  };
}

function pullPiece(
  pull: Pull,
  at: string,
  epics: readonly PlanEpic[],
  issues: readonly Issue[],
): Piece {
  return {
    kind: 'pull',
    number: pull.number,
    title: pull.title,
    url: pull.url,
    at,
    v01: false,
    epic: pullEpicName(pull, epics, issues),
  };
}

function sortNewestPieces(pieces: readonly Piece[]): readonly Piece[] {
  return [...pieces].sort((a, b) => time(b.at) - time(a.at) || a.number - b.number);
}

function makeFinished(ctx: Context, epics: readonly PlanEpic[]): readonly Piece[] {
  const batches = batchNumbers(ctx.pulls);
  const closed: Issue[] = [];
  const pieces: Piece[] = [];
  for (const issue of ctx.usableIssues) {
    if (!issue.closed || issue.labels.includes('epic') || issue.closedAt === null) {
      continue;
    }
    closed.push(issue);
    pieces.push(issuePiece(issue, issue.closedAt, epics));
  }
  for (const pull of ctx.pulls) {
    if (pull.state !== 'merged' || pull.mergedAt === null || batches.has(pull.number)) {
      continue;
    }
    if (closed.some((issue) => mergedPullReplacesIssue(pull, issue))) {
      continue;
    }
    pieces.push(pullPiece(pull, pull.mergedAt, epics, ctx.usableIssues));
  }
  return sortNewestPieces(pieces);
}

function makeOpened(ctx: Context, epics: readonly PlanEpic[]): readonly Piece[] {
  const pieces: Piece[] = [];
  for (const issue of ctx.usableIssues) {
    if (issue.labels.includes('epic') || !issue.trusted) {
      continue;
    }
    pieces.push(issuePiece(issue, issue.opened, epics));
  }
  return sortNewestPieces(pieces);
}

function checksForIssue(checks: readonly CheckRow[], number: number): readonly number[] {
  return checks
    .filter((check) => !check.proven && check.issues.includes(number))
    .map((check) => check.n)
    .sort((a, b) => a - b);
}

function activeOrder(a: ActivePiece, b: ActivePiece): number {
  if (a.checks.length > 0 !== b.checks.length > 0) {
    return a.checks.length > 0 ? -1 : 1;
  }
  if (a.checks.length > 0) {
    const lowA = a.checks[0] ?? 0;
    const lowB = b.checks[0] ?? 0;
    if (lowA !== lowB) {
      return lowA - lowB;
    }
  }
  if (a.v01 !== b.v01) {
    return a.v01 ? -1 : 1;
  }
  return time(b.at) - time(a.at) || a.number - b.number;
}

function makeActive(
  ctx: Context,
  epics: readonly PlanEpic[],
  checks: readonly CheckRow[],
): readonly ActivePiece[] {
  const pieces: ActivePiece[] = [];
  for (const entry of issueItems(ctx)) {
    const issue = entry.issue;
    const item = entry.item;
    if (item.state !== 'building' && item.state !== 'review') {
      continue;
    }
    pieces.push({
      kind: 'issue',
      number: issue.number,
      title: issue.title,
      url: issue.url,
      at: item.start,
      v01: item.v01,
      epic: issueEpicName(issue, epics),
      state: item.state,
      pulls: item.pulls,
      checks: checksForIssue(checks, issue.number),
    });
  }
  for (const pull of ctx.pulls) {
    if (pull.state !== 'open') {
      continue;
    }
    if (ctx.usableIssues.some((issue) => ownsOpenPull(issue) && pullBelongsTo(pull, issue))) {
      continue;
    }
    const state = pull.draft ? 'building' : 'review';
    pieces.push({
      kind: 'pull',
      number: pull.number,
      title: pull.title,
      url: pull.url,
      at: pull.opened,
      v01: false,
      epic: pullEpicName(pull, epics, ctx.usableIssues),
      state,
      pulls: [],
      checks: [],
    });
  }
  return pieces.sort(activeOrder);
}

function startedIssuePieces(ctx: Context, epics: readonly PlanEpic[]): readonly Piece[] {
  const pieces: Piece[] = [];
  for (const entry of issueItems(ctx)) {
    const issue = entry.issue;
    const item = entry.item;
    if (item.state !== 'done' && item.state !== 'building' && item.state !== 'review') {
      continue;
    }
    if (issue.started === null && item.pulls.length === 0) {
      continue;
    }
    pieces.push(issuePiece(issue, item.start, epics));
  }
  return pieces;
}

function addStartedPulls(
  pieces: Map<string, Piece>,
  list: readonly Piece[],
  pulls: ReadonlyMap<number, Pull>,
): void {
  for (const piece of list) {
    if (piece.kind !== 'pull') {
      continue;
    }
    const key = `pull:${piece.number}`;
    if (pieces.has(key)) {
      continue;
    }
    const pull = pulls.get(piece.number);
    if (pull === undefined) {
      continue;
    }
    pieces.set(key, {
      kind: 'pull',
      number: piece.number,
      title: piece.title,
      url: piece.url,
      at: pull.opened,
      v01: piece.v01,
      epic: piece.epic,
    });
  }
}

function makeStarted(
  ctx: Context,
  epics: readonly PlanEpic[],
  finished: readonly Piece[],
  active: readonly ActivePiece[],
): readonly Piece[] {
  const pieces = new Map<string, Piece>();
  for (const piece of startedIssuePieces(ctx, epics)) {
    pieces.set(`issue:${piece.number}`, piece);
  }
  const pulls = new Map<number, Pull>();
  for (const pull of ctx.pulls) {
    pulls.set(pull.number, pull);
  }
  addStartedPulls(pieces, finished, pulls);
  addStartedPulls(pieces, active, pulls);
  return sortNewestPieces([...pieces.values()]);
}

function countPointsNext(active: readonly ActivePiece[], checks: readonly CheckRow[]): number {
  const numbers = new Set<number>();
  for (const piece of active) {
    if (piece.kind === 'issue') {
      numbers.add(piece.number);
    }
  }
  return checks.filter(
    (check) => !check.built && check.issues.some((number) => numbers.has(number)),
  ).length;
}

/** Makes the whole board from the plan and the GitHub data, at the given time. */
export function makeBoard(source: Source, now: Date): Board {
  const mergedPulls = source.pulls.filter((pull) => pull.state === 'merged');
  const times = mergeTimes(mergedPulls);
  const likelyMs = times[Math.ceil(times.length * 0.9) - 1] ?? null;
  const ctx = makeContext(source, likelyMs !== null);
  const checkProblems: string[] = [];
  const byNumber = new Map(source.issues.map((issue) => [issue.number, issue]));
  const checks = source.plan.checks.map((check) => checkRow(check, byNumber, ctx, checkProblems));
  const built = checks.filter((check) => check.built).length;
  const proven = checks.filter((check) => check.proven).length;
  const total = checks.length;
  const rows = makeEpics(source.plan.epics, ctx);
  const active = makeActive(ctx, source.plan.epics, checks);
  const finished = makeFinished(ctx, source.plan.epics);
  const opened = makeOpened(ctx, source.plan.epics);
  const started = makeStarted(ctx, source.plan.epics, finished, active);
  return {
    repo: source.repo,
    readAt: now.toISOString(),
    percent: total === 0 ? 0 : Math.round((100 * (built + proven)) / (2 * total)),
    built,
    proven,
    total,
    checks,
    pieces: countPieces(source.issues),
    merged: mergedPulls.length,
    medianHours: hours(medianOf(times)),
    likelyHours: hours(likelyMs),
    epics: rows.epics,
    others: rows.others,
    problems: [...source.plan.problems, ...checkProblems],
    finished,
    opened,
    active,
    started,
    pointsNext: countPointsNext(active, checks),
  };
}
