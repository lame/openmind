import { describe, expect, it } from 'vitest';
import type { Issue, Pull } from './github.ts';
import { makeBoard, type Item, type Source } from './progress.ts';
import type { Check, Plan, PlanEpic } from './plan.ts';

const NOW = new Date('2026-03-01T12:00:00Z');
const NOW_ISO = NOW.toISOString();

function issue(number: number, more: Partial<Issue> = {}): Issue {
  return {
    number,
    title: `Issue ${number}`,
    body: '',
    url: `https://github.com/o/r/issues/${number}`,
    closed: false,
    notPlanned: false,
    trusted: true,
    started: null,
    opened: '2026-01-01T00:00:00Z',
    closedAt: null,
    labels: [],
    milestone: null,
    parent: null,
    ...more,
  };
}

function pull(number: number, more: Partial<Pull> = {}): Pull {
  return {
    number,
    title: `Pull ${number}`,
    url: `https://github.com/o/r/pull/${number}`,
    state: 'open',
    draft: false,
    opened: '2026-01-01T00:00:00Z',
    mergedAt: null,
    branch: `pull-${number}`,
    outside: false,
    closes: [],
    merge: null,
    ...more,
  };
}

function check(n: number, more: Partial<Check> = {}): Check {
  return {
    n,
    question: `Question ${n}`,
    today: 'No. Built',
    built: true,
    proven: false,
    issues: [],
    ...more,
  };
}

function epic(n: number, more: Partial<PlanEpic> = {}): PlanEpic {
  return {
    n,
    name: `Epic ${n}`,
    goal: `Goal ${n}`,
    state: 'Built',
    when: 'v0.1',
    inV01: true,
    issue: 100 + n,
    pulls: [],
    issues: [],
    ...more,
  };
}

function source(more: {
  readonly plan?: Plan;
  readonly issues?: readonly Issue[];
  readonly pulls?: readonly Pull[];
}): Source {
  return {
    repo: 'o/r',
    plan: more.plan ?? { checks: [], epics: [], problems: [] },
    issues: more.issues ?? [],
    pulls: more.pulls ?? [],
  };
}

function itemOf(items: readonly Item[], number: number): Item {
  const found = items.find((item) => item.number === number);
  if (found === undefined) {
    throw new Error(`Item ${number} is missing.`);
  }
  return found;
}

describe('counts and percentage', () => {
  it('counts built, proven, pieces, merged and the median in hours', () => {
    const board = makeBoard(
      source({
        plan: {
          checks: [
            check(1, { built: false, proven: false }),
            check(2, { built: true, proven: false }),
            check(3, { built: true, proven: true }),
          ],
          epics: [epic(0)],
          problems: ['A plan problem.'],
        },
        issues: [
          issue(1, { milestone: 'v0.1', closed: true, closedAt: '2026-02-01T00:00:00Z' }),
          issue(2, { milestone: 'v0.1' }),
          issue(3, { milestone: 'v0.1', closed: true, notPlanned: true }),
          issue(4, { milestone: 'later', closed: true }),
        ],
        pulls: [
          pull(10, {
            state: 'merged',
            opened: '2026-01-01T00:00:00Z',
            mergedAt: '2026-01-01T10:00:00Z',
          }),
          pull(11, {
            state: 'merged',
            opened: '2026-01-01T00:00:00Z',
            mergedAt: '2026-01-01T20:00:00Z',
          }),
          pull(12, {
            state: 'merged',
            opened: '2026-01-01T00:00:00Z',
            mergedAt: '2026-01-01T08:00:00Z',
          }),
          pull(13, { state: 'closed' }),
          pull(14, { state: 'open', outside: true }),
          pull(15, {
            state: 'merged',
            outside: true,
            opened: '2026-01-01T00:00:00Z',
            mergedAt: '2026-01-01T04:00:00Z',
          }),
        ],
      }),
      NOW,
    );
    expect(board.percent).toBe(50);
    expect(board.built).toBe(2);
    expect(board.proven).toBe(1);
    expect(board.total).toBe(3);
    expect(board.pieces).toEqual({ done: 1, total: 2 });
    expect(board.merged).toBe(4);
    expect(board.medianHours).toBe(9);
    expect(board.likelyHours).toBe(20);
    expect(board.problems).toEqual(['A plan problem.']);
    expect(board.readAt).toBe(NOW_ISO);
  });

  it('gives no percentage and no median with nothing to count', () => {
    const board = makeBoard(source({}), NOW);
    expect(board.percent).toBe(0);
    expect(board.medianHours).toBeNull();
    expect(board.likelyHours).toBeNull();
    expect(board.pieces).toEqual({ done: 0, total: 0 });
  });

  it('rounds the median to one decimal', () => {
    const board = makeBoard(
      source({
        pulls: [
          pull(1, {
            state: 'merged',
            opened: '2026-01-01T00:00:00Z',
            mergedAt: '2026-01-01T02:15:00Z',
          }),
        ],
      }),
      NOW,
    );
    expect(board.medianHours).toBe(2.3);
  });

  it('says within which time nine of ten pull requests were merged', () => {
    const merged = Array.from({ length: 10 }, (_, at) =>
      pull(at + 1, {
        state: 'merged',
        opened: '2026-01-01T00:00:00Z',
        mergedAt: `2026-01-01T${String(at + 1).padStart(2, '0')}:00:00Z`,
      }),
    );
    expect(makeBoard(source({ pulls: merged }), NOW).likelyHours).toBe(9);
  });
});

describe('checks', () => {
  it('links the issues of a check and reports closed issues without Yes', () => {
    const board = makeBoard(
      source({
        plan: {
          checks: [
            check(1, { n: 3, proven: false, built: true, issues: [1] }),
            check(2, { n: 4, proven: false, built: true, issues: [1, 2] }),
            check(3, { n: 5, proven: true, built: true, issues: [1] }),
            check(4, { n: 6, proven: false, built: false, issues: [] }),
            check(5, { n: 7, proven: false, built: true, issues: [9] }),
          ],
          epics: [],
          problems: [],
        },
        issues: [
          issue(1, { closed: true, closedAt: '2026-02-01T00:00:00Z', title: 'Closed one' }),
          issue(2, { title: 'Open one' }),
        ],
      }),
      NOW,
    );
    expect(board.checks[0]?.links).toEqual([
      {
        number: 1,
        url: 'https://github.com/o/r/issues/1',
        title: 'Closed one',
        state: 'done',
      },
    ]);
    expect(board.checks[1]?.links.map((link) => link.state)).toEqual(['done', 'todo']);
    expect(board.problems).toEqual([
      'All issues of check 3 are closed, but the plan does not answer it with Yes.',
    ]);
  });

  it('marks a not planned issue as dropped and does not count it as closed', () => {
    const board = makeBoard(
      source({
        plan: {
          checks: [check(1, { n: 3, proven: false, built: true, issues: [1] })],
          epics: [],
          problems: [],
        },
        issues: [
          issue(1, {
            closed: true,
            notPlanned: true,
            closedAt: '2026-02-01T00:00:00Z',
          }),
        ],
      }),
      NOW,
    );
    expect(board.checks[0]?.links.map((link) => link.state)).toEqual(['dropped']);
    expect(board.problems).toEqual([]);
  });
});

describe('states', () => {
  it('chooses the state of an issue from closed, pull requests and labels', () => {
    const issues = [
      issue(1, { closed: true, closedAt: '2026-02-01T00:00:00Z' }),
      issue(2),
      issue(3),
      issue(4, { labels: ['in progress'] }),
      issue(5, { labels: ['in progress'] }),
      issue(6, { labels: ['needs a decision'] }),
      issue(7, { labels: ['waiting'] }),
      issue(8, { labels: ['waiting', 'needs a decision'] }),
      issue(9, { labels: ['in progress', 'needs a decision'] }),
      issue(10),
    ];
    const pulls = [
      pull(20, { closes: [2] }),
      pull(21, { draft: true, closes: [3] }),
      pull(22, { closes: [5] }),
      pull(23, { draft: true, closes: [5] }),
    ];
    const board = makeBoard(source({ issues, pulls }), NOW);
    const states = issues.map((one) => itemOf(board.others, one.number).state);
    expect(states).toEqual([
      'done',
      'review',
      'building',
      'building',
      'building',
      'decision',
      'waiting',
      'decision',
      'building',
      'todo',
    ]);
  });
});

describe('pull requests and issues', () => {
  it('matches a branch name in the issue body only as a whole word and only when open', () => {
    const issues = [
      issue(1, { body: 'see feat/x here', opened: '2026-02-01T00:00:00Z' }),
      issue(2, { body: 'afeat/y feat/y2 feat/y-y /feat/y _feat/y' }),
      issue(3, { body: 'feat/z.' }),
      issue(4, { body: 'feat/w', opened: '2026-02-02T00:00:00Z' }),
      issue(5, { opened: '2026-02-01T00:00:00Z' }),
      issue(6, { body: 'feat/q' }),
      issue(7, { closed: true, closedAt: '2026-02-05T00:00:00Z' }),
      issue(8),
    ];
    const pulls = [
      pull(20, { branch: 'feat/x', opened: '2026-01-15T00:00:00Z' }),
      pull(21, { branch: 'feat/y' }),
      pull(22, { branch: 'feat/z' }),
      pull(23, {
        branch: 'feat/w',
        state: 'merged',
        opened: '2026-01-10T00:00:00Z',
        mergedAt: '2026-01-11T00:00:00Z',
      }),
      pull(24, { branch: 'other', closes: [5], opened: '2026-02-10T00:00:00Z' }),
      pull(25, { branch: 'feat/q', outside: true }),
      pull(26, {
        closes: [7],
        outside: true,
        state: 'merged',
        opened: '2026-01-10T00:00:00Z',
        mergedAt: '2026-01-12T00:00:00Z',
      }),
      pull(27, { state: 'closed', closes: [8] }),
    ];
    const board = makeBoard(source({ issues, pulls }), NOW);
    const one = itemOf(board.others, 1);
    expect(one.state).toBe('review');
    expect(one.start).toBe('2026-01-15T00:00:00Z');
    expect(one.pulls).toEqual([20]);
    const two = itemOf(board.others, 2);
    expect(two.state).toBe('todo');
    expect(two.pulls).toEqual([]);
    expect(itemOf(board.others, 3).pulls).toEqual([22]);
    expect(itemOf(board.others, 4).pulls).toEqual([]);
    expect(itemOf(board.others, 4).start).toBe('2026-02-02T00:00:00Z');
    const five = itemOf(board.others, 5);
    expect(five.pulls).toEqual([24]);
    expect(five.start).toBe('2026-02-10T00:00:00Z');
    expect(itemOf(board.others, 6).pulls).toEqual([]);
    const seven = itemOf(board.others, 7);
    expect(seven.state).toBe('done');
    expect(seven.pulls).toEqual([26]);
    expect(seven.start).toBe('2026-01-10T00:00:00Z');
    expect(seven.end).toBe('2026-02-05T00:00:00Z');
    expect(itemOf(board.others, 8).pulls).toEqual([]);
    expect(itemOf(board.others, 8).state).toBe('todo');
    expect(board.others.some((item) => item.number === 25)).toBe(false);
    expect(board.others.some((item) => item.number === 27)).toBe(false);
  });

  it('uses the earliest opened pull request and sorts pull numbers', () => {
    const issues = [issue(1, { opened: '2026-02-01T00:00:00Z' })];
    const pulls = [
      pull(30, { closes: [1], opened: '2026-01-20T00:00:00Z' }),
      pull(20, { closes: [1], opened: '2026-01-10T00:00:00Z' }),
    ];
    const board = makeBoard(source({ issues, pulls }), NOW);
    const one = itemOf(board.others, 1);
    expect(one.start).toBe('2026-01-10T00:00:00Z');
    expect(one.pulls).toEqual([20, 30]);
  });

  it('marks open v0.1 issues that are building, in review or not started as estimated', () => {
    const median = pull(99, {
      state: 'merged',
      opened: '2026-02-01T00:00:00Z',
      mergedAt: '2026-02-01T05:00:00Z',
    });
    const issues = [
      issue(1, { milestone: 'v0.1', opened: '2026-02-10T00:00:00Z' }),
      issue(2, { milestone: 'v0.1' }),
      issue(3, { milestone: 'v0.1' }),
      issue(4, { milestone: 'v0.1', labels: ['waiting'] }),
      issue(5, { milestone: 'v0.1', labels: ['needs a decision'] }),
      issue(6, { opened: '2026-02-10T00:00:00Z' }),
      issue(7, { milestone: 'v0.1', labels: ['in progress'] }),
      issue(8, {
        milestone: 'v0.1',
        closed: true,
        opened: '2026-01-01T00:00:00Z',
        closedAt: '2026-02-01T00:00:00Z',
      }),
    ];
    const pulls = [
      median,
      pull(20, { closes: [2], opened: '2026-03-01T10:00:00Z' }),
      pull(21, { closes: [3], opened: '2026-03-01T05:00:00Z' }),
      pull(22, { closes: [7], draft: true, opened: '2026-03-01T10:00:00Z' }),
    ];
    const board = makeBoard(source({ issues, pulls }), NOW);
    expect(issues.map((one) => itemOf(board.others, one.number).estimated)).toEqual([
      true,
      true,
      true,
      false,
      false,
      false,
      true,
      false,
    ]);
    expect(board.likelyHours).toBe(5);
    expect(itemOf(board.others, 8).end).toBe('2026-02-01T00:00:00Z');
  });

  it('has no estimate without a merged pull request', () => {
    const board = makeBoard(
      source({ issues: [issue(1, { milestone: 'v0.1', opened: '2026-02-10T00:00:00Z' })] }),
      NOW,
    );
    expect(board.medianHours).toBeNull();
    expect(board.likelyHours).toBeNull();
    expect(itemOf(board.others, 1).estimated).toBe(false);
  });

  it('never starts an issue after its end', () => {
    const issues = [
      issue(1, {
        closed: true,
        opened: '2026-02-10T00:00:00Z',
        closedAt: '2026-02-01T00:00:00Z',
      }),
      issue(2, {
        closed: true,
        opened: '2026-01-01T00:00:00Z',
        closedAt: '2026-02-01T00:00:00Z',
      }),
    ];
    const pulls = [pull(20, { closes: [2], opened: '2026-03-01T00:00:00Z' })];
    const board = makeBoard(source({ issues, pulls }), NOW);
    expect(itemOf(board.others, 1).start).toBe('2026-02-01T00:00:00Z');
    expect(itemOf(board.others, 2).start).toBe('2026-02-01T00:00:00Z');
  });

  it('does not depend on now except readAt', () => {
    const data = source({
      plan: { checks: [], epics: [epic(0, { issues: [1] })], problems: [] },
      issues: [issue(1, { milestone: 'v0.1' })],
      pulls: [
        pull(20, {
          state: 'merged',
          opened: '2026-01-01T00:00:00Z',
          mergedAt: '2026-01-01T05:00:00Z',
        }),
      ],
    });
    const first = makeBoard(data, new Date('2026-03-01T12:00:00Z'));
    const later = makeBoard(data, new Date('2026-04-01T12:00:00Z'));
    const withoutReadAt = (board: typeof first) =>
      JSON.stringify(board, (key: string, value: unknown): unknown =>
        key === 'readAt' ? undefined : value,
      );
    expect(withoutReadAt(first)).toBe(withoutReadAt(later));
  });
});

describe('epics', () => {
  it('puts issues in epics by parent, then by section list, and orders the rows', () => {
    const plan: Plan = {
      checks: [],
      epics: [
        epic(0, { issue: 100, pulls: [50, 51, 52, 53], issues: [1, 3] }),
        epic(1, { issue: 200, pulls: [], issues: [] }),
      ],
      problems: [],
    };
    const issues = [
      issue(1, {
        milestone: 'v0.1',
        opened: '2026-01-05T00:00:00Z',
      }),
      issue(2, { parent: 200, opened: '2026-01-03T00:00:00Z' }),
      issue(3, { milestone: 'v0.1', opened: '2026-01-01T00:00:00Z' }),
      issue(4, { parent: 100, opened: '2026-01-01T00:00:00Z' }),
      issue(5, { labels: ['epic'] }),
      issue(6, { notPlanned: true }),
      issue(7, { opened: '2026-01-04T00:00:00Z' }),
      issue(100, { labels: ['epic'], url: 'https://github.com/o/r/issues/100' }),
    ];
    const pulls = [
      pull(50, {
        state: 'merged',
        opened: '2026-02-01T00:00:00Z',
        mergedAt: '2026-02-02T00:00:00Z',
      }),
      pull(51, { outside: true }),
      pull(52, { state: 'closed' }),
      pull(53, {
        state: 'merged',
        closes: [1],
        opened: '2026-01-15T00:00:00Z',
        mergedAt: '2026-01-16T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    const first = board.epics[0];
    const second = board.epics[1];
    if (first === undefined || second === undefined) {
      throw new Error('The test is missing an epic.');
    }
    expect(first.url).toBe('https://github.com/o/r/issues/100');
    expect(first.items.map((item) => [item.kind, item.number])).toEqual([
      ['issue', 3],
      ['issue', 1],
      ['issue', 4],
      ['pull', 53],
      ['pull', 50],
    ]);
    expect(first.items[0]?.v01).toBe(true);
    expect(first.items[2]?.v01).toBe(false);
    expect(itemOf(first.items, 53)).toMatchObject({
      kind: 'pull',
      state: 'done',
      start: '2026-01-15T00:00:00Z',
      end: '2026-01-16T00:00:00Z',
      v01: false,
      pulls: [],
    });
    expect(itemOf(first.items, 1).pulls).toEqual([53]);
    expect(second.url).toBe('https://github.com/o/r/issues/200');
    expect(second.items.map((item) => item.number)).toEqual([2]);
    expect(board.others.map((item) => item.number)).toEqual([7]);
  });

  it('joins worked spans that overlap or touch, and includes building and review until now', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { issue: 100, issues: [1, 2, 3, 4, 5, 6] })],
      problems: [],
    };
    const issues = [
      issue(1, {
        closed: true,
        opened: '2026-01-01T00:00:00Z',
        closedAt: '2026-01-10T00:00:00Z',
      }),
      issue(2, {
        closed: true,
        opened: '2026-01-10T00:00:00Z',
        closedAt: '2026-01-20T00:00:00Z',
      }),
      issue(3, {
        labels: ['in progress'],
        opened: '2026-03-01T10:00:00Z',
      }),
      issue(4, {
        closed: true,
        opened: '2026-02-01T00:00:00Z',
        closedAt: '2026-02-05T00:00:00Z',
      }),
      issue(5, { opened: '2026-03-01T09:00:00Z' }),
      issue(6, { labels: ['waiting'], opened: '2026-01-02T00:00:00Z' }),
    ];
    const pulls = [pull(20, { closes: [5], opened: '2026-03-01T09:00:00Z' })];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.epics[0]?.worked).toEqual([
      { start: '2026-01-01T00:00:00Z', end: '2026-01-20T00:00:00Z' },
      { start: '2026-02-01T00:00:00Z', end: '2026-02-05T00:00:00Z' },
      { start: '2026-03-01T09:00:00Z', end: null },
    ]);
  });
});

describe('others', () => {
  it('shows unowned open pulls, unnamed merged pulls and issues outside epics, newest first', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { issue: 100, pulls: [40], issues: [3] })],
      problems: [],
    };
    const issues = [
      issue(2, { opened: '2026-01-10T00:00:00Z' }),
      issue(3),
      issue(4, {
        opened: '2026-01-05T00:00:00Z',
        closed: true,
        closedAt: '2026-01-06T00:00:00Z',
      }),
      issue(5, { labels: ['epic'] }),
      issue(6, { notPlanned: true }),
      issue(7, { opened: '2026-01-01T00:00:00Z' }),
      issue(100, { labels: ['epic'] }),
    ];
    const pulls = [
      pull(10, { opened: '2026-02-01T00:00:00Z' }),
      pull(11, { draft: true, opened: '2026-01-20T00:00:00Z' }),
      pull(12, { outside: true }),
      pull(13, { state: 'closed' }),
      pull(40, {
        state: 'merged',
        opened: '2026-01-01T00:00:00Z',
        mergedAt: '2026-01-02T00:00:00Z',
      }),
      pull(41, {
        state: 'merged',
        closes: [3],
        opened: '2026-01-03T00:00:00Z',
        mergedAt: '2026-01-04T00:00:00Z',
      }),
      pull(43, {
        state: 'merged',
        opened: '2026-01-15T00:00:00Z',
        mergedAt: '2026-01-16T00:00:00Z',
      }),
      pull(44, { closes: [7], opened: '2025-12-31T00:00:00Z' }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.others.map((item) => [item.number, item.state])).toEqual([
      [10, 'review'],
      [11, 'building'],
      [43, 'done'],
      [2, 'todo'],
      [4, 'done'],
      [7, 'review'],
    ]);
    expect(itemOf(board.others, 43)).toMatchObject({
      kind: 'pull',
      start: '2026-01-15T00:00:00Z',
      end: '2026-01-16T00:00:00Z',
    });
    expect(itemOf(board.others, 7).pulls).toEqual([44]);
    expect(board.others.some((item) => [12, 13, 40, 41, 44].includes(item.number))).toBe(false);
  });
});

describe('ownership', () => {
  it('ignores a branch name in an untrusted issue body', () => {
    const issues = [issue(1, { trusted: false, body: 'feat/x' })];
    const pulls = [pull(20, { branch: 'feat/x' })];
    const board = makeBoard(source({ issues, pulls }), NOW);
    const one = itemOf(board.others, 1);
    expect(one.pulls).toEqual([]);
    expect(one.state).toBe('todo');
    const pr = itemOf(board.others, 20);
    expect(pr.kind).toBe('pull');
    expect(pr.state).toBe('review');
  });

  it('hides an open pull only when an open issue with a row owns it', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { issue: 100, issues: [] })],
      problems: [],
    };
    const issues = [
      issue(1, { closed: true, closedAt: '2026-02-01T00:00:00Z', body: 'feat/closed' }),
      issue(2, { labels: ['epic'], body: 'feat/epic' }),
      issue(3, { trusted: false, body: 'feat/out' }),
      issue(4, { body: 'feat/open' }),
      issue(5, { closed: true, closedAt: '2026-02-01T00:00:00Z' }),
      issue(100, { labels: ['epic'] }),
    ];
    const pulls = [
      pull(20, { branch: 'feat/closed', opened: '2026-01-20T00:00:00Z' }),
      pull(21, { branch: 'feat/epic', opened: '2026-01-21T00:00:00Z' }),
      pull(22, { branch: 'feat/out', opened: '2026-01-22T00:00:00Z' }),
      pull(23, { branch: 'feat/open', opened: '2026-01-23T00:00:00Z' }),
      pull(24, { branch: 'other', closes: [5], opened: '2026-01-24T00:00:00Z' }),
      pull(25, {
        state: 'merged',
        closes: [2],
        opened: '2026-01-25T00:00:00Z',
        mergedAt: '2026-01-26T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    const pullNumbers = board.others
      .filter((item) => item.kind === 'pull')
      .map((item) => item.number)
      .sort((a, b) => a - b);
    expect(pullNumbers).toEqual([20, 21, 22, 24, 25]);
    expect(itemOf(board.others, 4).pulls).toEqual([23]);
    expect(itemOf(board.others, 1).pulls).toEqual([20]);
  });

  it('does not list a merged pull twice when an issue in others names it', () => {
    const issues = [issue(7)];
    const pulls = [
      pull(30, {
        state: 'merged',
        closes: [7],
        opened: '2026-01-01T00:00:00Z',
        mergedAt: '2026-01-02T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ issues, pulls }), NOW);
    expect(board.others.map((item) => [item.kind, item.number])).toEqual([['issue', 7]]);
    expect(itemOf(board.others, 7).pulls).toEqual([30]);
  });
});

describe('open ended worked spans', () => {
  it('joins later done spans into a span that runs until now', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { issue: 100, issues: [1, 2] })],
      problems: [],
    };
    const issues = [
      issue(1, { labels: ['in progress'], opened: '2026-01-15T00:00:00Z' }),
      issue(2, {
        closed: true,
        opened: '2026-02-01T00:00:00Z',
        closedAt: '2026-02-05T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ plan, issues }), NOW);
    expect(board.epics[0]?.worked).toEqual([{ start: '2026-01-15T00:00:00Z', end: null }]);
  });
});

describe('new board lists', () => {
  it('starts an issue at the earliest started label or pull request, else its opened time', () => {
    const issues = [
      issue(1, { started: '2026-01-10T00:00:00Z' }),
      issue(2, { started: '2026-01-10T00:00:00Z' }),
      issue(3),
      issue(4, {
        started: '2026-01-20T00:00:00Z',
        closed: true,
        closedAt: '2026-01-15T00:00:00Z',
      }),
    ];
    const pulls = [pull(20, { closes: [2], opened: '2026-01-05T00:00:00Z' })];
    const board = makeBoard(source({ issues, pulls }), NOW);
    expect(itemOf(board.others, 1).start).toBe('2026-01-10T00:00:00Z');
    expect(itemOf(board.others, 2).start).toBe('2026-01-05T00:00:00Z');
    expect(itemOf(board.others, 3).start).toBe('2026-01-01T00:00:00Z');
    expect(itemOf(board.others, 4).start).toBe('2026-01-15T00:00:00Z');
  });

  it('leaves out batches from finished', () => {
    const pulls = [
      pull(16, { state: 'closed', merge: { commit: 'c4', by: null } }),
      pull(15, {
        state: 'merged',
        merge: { commit: 'c4', by: 15 },
        mergedAt: '2026-03-01T05:00:00Z',
      }),
      pull(14, {
        state: 'merged',
        merge: { commit: 'c3', by: 13 },
        mergedAt: '2026-03-01T04:00:00Z',
      }),
      pull(13, {
        state: 'merged',
        merge: { commit: 'c3', by: 13 },
        mergedAt: '2026-03-01T03:00:00Z',
      }),
      pull(12, {
        state: 'merged',
        merge: { commit: 'c2', by: 12 },
        mergedAt: '2026-03-01T02:00:00Z',
      }),
      pull(11, {
        state: 'merged',
        merge: { commit: 'c1', by: null },
        mergedAt: '2026-03-01T01:00:00Z',
      }),
      pull(10, {
        state: 'merged',
        merge: { commit: 'c1', by: 10 },
        mergedAt: '2026-03-01T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ pulls }), NOW);
    expect(board.finished.map((piece) => [piece.kind, piece.number])).toEqual([
      ['pull', 15],
      ['pull', 14],
      ['pull', 12],
      ['pull', 11],
    ]);
  });

  it('lists finished, opened and active pieces with epics and checks', () => {
    const plan: Plan = {
      checks: [
        check(1, { n: 1, proven: true, built: true, issues: [1] }),
        check(2, { n: 3, proven: false, built: false, issues: [1] }),
        check(3, { n: 8, proven: false, built: true, issues: [1] }),
        check(4, { n: 4, proven: false, built: false, issues: [2] }),
        check(5, { n: 5, proven: false, built: false, issues: [3] }),
      ],
      epics: [epic(0, { n: 0, name: 'Access', issue: 100, issues: [1, 2, 3, 4], pulls: [16] })],
      problems: [],
    };
    const issues = [
      issue(1, {
        closed: true,
        closedAt: '2026-02-01T00:00:00Z',
        body: 'see branch/1 here',
      }),
      issue(2, {
        closed: true,
        closedAt: '2026-02-02T00:00:00Z',
        trusted: false,
        body: 'branch/2',
      }),
      issue(3, { closed: true, closedAt: '2026-02-03T00:00:00Z', notPlanned: true }),
      issue(4, { closed: true, closedAt: '2026-02-04T00:00:00Z', labels: ['epic'] }),
      issue(5, { opened: '2026-02-05T00:00:00Z' }),
      issue(6, { opened: '2026-02-06T00:00:00Z', parent: 100, milestone: 'v0.1' }),
      issue(7, { opened: '2026-02-07T00:00:00Z', trusted: false }),
    ];
    const pulls = [
      pull(10, { state: 'merged', mergedAt: '2026-02-01T00:30:00Z', closes: [1] }),
      pull(11, {
        state: 'merged',
        mergedAt: '2026-02-01T00:45:00Z',
        branch: 'branch/1',
      }),
      pull(12, {
        state: 'merged',
        mergedAt: '2026-03-01T02:00:00Z',
        branch: 'branch/2',
      }),
      pull(13, { state: 'merged', mergedAt: '2026-03-01T03:00:00Z', closes: [3] }),
      pull(14, { state: 'merged', mergedAt: '2026-03-01T04:00:00Z', closes: [4] }),
      pull(15, { state: 'merged', mergedAt: '2026-03-01T05:00:00Z', closes: [5] }),
      pull(16, { state: 'merged', mergedAt: '2026-03-01T06:00:00Z' }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.finished.map((piece) => piece.number)).toEqual([16, 15, 14, 13, 12, 2, 1]);
    expect(board.finished.find((piece) => piece.number === 16)?.epic).toBe('Access');
    expect(board.finished.find((piece) => piece.number === 12)?.epic).toBeNull();
    expect(board.finished.find((piece) => piece.number === 1)?.v01).toBe(false);
    expect(board.opened.map((piece) => piece.number)).toEqual([6, 5, 1]);
    expect(board.opened.find((piece) => piece.number === 6)).toMatchObject({
      kind: 'issue',
      v01: true,
      epic: 'Access',
    });
    expect(board.opened.some((piece) => piece.number === 2)).toBe(false);
  });

  it('orders active pieces and counts the checks they can finish', () => {
    const plan: Plan = {
      checks: [
        check(1, { n: 3, proven: false, built: false, issues: [1] }),
        check(2, { n: 8, proven: false, built: true, issues: [1] }),
        check(3, { n: 4, proven: false, built: false, issues: [2] }),
        check(4, { n: 5, proven: false, built: false, issues: [3] }),
      ],
      epics: [epic(0, { n: 0, name: 'Access', issue: 100, issues: [1, 2, 3, 4] })],
      problems: [],
    };
    const issues = [
      issue(1, {
        opened: '2026-01-01T00:00:00Z',
        started: '2026-01-05T00:00:00Z',
      }),
      issue(2, {
        opened: '2026-01-01T00:00:00Z',
        started: '2026-01-10T00:00:00Z',
        labels: ['in progress'],
        milestone: 'v0.1',
      }),
      issue(3, { labels: ['waiting'] }),
      issue(4),
      issue(5, { closed: true, closedAt: '2026-01-02T00:00:00Z' }),
      issue(6, { opened: '2026-01-12T00:00:00Z', labels: ['in progress'], milestone: 'v0.1' }),
      issue(7, { opened: '2026-01-11T00:00:00Z', labels: ['in progress'] }),
      issue(8, { opened: '2026-01-13T00:00:00Z', labels: ['in progress'], milestone: 'v0.1' }),
    ];
    const pulls = [
      pull(20, { closes: [1], opened: '2026-01-02T00:00:00Z' }),
      pull(30, { draft: true, opened: '2026-01-14T00:00:00Z' }),
      pull(31, { opened: '2026-01-09T00:00:00Z' }),
      pull(32, { closes: [5] }),
      pull(33, { outside: true }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.active.map((piece) => [piece.kind, piece.number])).toEqual([
      ['issue', 1],
      ['issue', 2],
      ['issue', 8],
      ['issue', 6],
      ['pull', 30],
      ['issue', 7],
      ['pull', 31],
      ['pull', 32],
    ]);
    const one = board.active[0];
    expect(one).toMatchObject({
      state: 'review',
      at: '2026-01-02T00:00:00Z',
      pulls: [20],
      checks: [3, 8],
      epic: 'Access',
    });
    const two = board.active[1];
    expect(two).toMatchObject({
      state: 'building',
      at: '2026-01-10T00:00:00Z',
      pulls: [],
      checks: [4],
      v01: true,
      epic: 'Access',
    });
    expect(board.active.find((piece) => piece.number === 30)).toMatchObject({
      kind: 'pull',
      state: 'building',
      checks: [],
      pulls: [],
      epic: null,
    });
    expect(board.active.find((piece) => piece.number === 31)?.state).toBe('review');
    expect(board.pointsNext).toBe(2);
  });

  it('still shows an open pull request when its issue is closed or an epic', () => {
    const issues = [
      issue(1, { closed: true, closedAt: '2026-01-05T00:00:00Z' }),
      issue(2, { labels: ['epic'] }),
    ];
    const pulls = [pull(10, { closes: [1] }), pull(11, { closes: [2] })];
    const board = makeBoard(source({ issues, pulls }), NOW);
    expect(board.active.map((piece) => piece.number)).toEqual([10, 11]);
  });
});

describe('finished together and started pieces', () => {
  it('keeps a merged pull when the same branch is used again later, by name and by closes', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { n: 0, name: 'Access', issue: 100, issues: [1, 2] })],
      problems: [],
    };
    const issues = [
      issue(1, {
        closed: true,
        closedAt: '2026-01-05T12:00:00Z',
        body: 'see branch/one here',
      }),
      issue(2, { closed: true, closedAt: '2026-01-05T12:00:00Z' }),
    ];
    const pulls = [
      pull(10, {
        state: 'merged',
        branch: 'branch/one',
        opened: '2026-01-05T10:00:00Z',
        mergedAt: '2026-01-05T12:30:00Z',
      }),
      pull(11, {
        state: 'merged',
        branch: 'branch/one',
        opened: '2026-01-05T11:00:00Z',
        mergedAt: '2026-01-08T12:00:00Z',
      }),
      pull(12, {
        state: 'merged',
        closes: [2],
        opened: '2026-01-05T10:00:00Z',
        mergedAt: '2026-01-05T12:30:00Z',
      }),
      pull(13, {
        state: 'merged',
        closes: [2],
        opened: '2026-01-08T10:00:00Z',
        mergedAt: '2026-01-08T12:00:00Z',
      }),
      pull(14, {
        state: 'merged',
        branch: 'branch/one',
        opened: '2026-01-05T12:10:00Z',
        mergedAt: '2026-01-05T12:20:00Z',
      }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.finished.map((piece) => piece.number)).toEqual([11, 13, 14, 1, 2]);
    expect(board.finished.find((piece) => piece.number === 11)?.epic).toBeNull();
    expect(board.finished.find((piece) => piece.number === 13)?.epic).toBe('Access');
    expect(board.finished.find((piece) => piece.number === 14)?.epic).toBeNull();
  });

  it('lists started pieces for finished and active work, newest first and without doubles', () => {
    const plan: Plan = {
      checks: [],
      epics: [epic(0, { n: 0, name: 'Access', issue: 100, issues: [1, 3] })],
      problems: [],
    };
    const issues = [
      issue(1, {
        closed: true,
        closedAt: '2026-01-10T00:00:00Z',
        started: '2026-01-03T00:00:00Z',
      }),
      issue(2, { closed: true, closedAt: '2026-01-11T00:00:00Z' }),
      issue(3, { closed: true, closedAt: '2026-01-12T00:00:00Z' }),
      issue(4, {
        started: '2026-01-05T00:00:00Z',
        labels: ['in progress'],
      }),
      issue(5, { labels: ['waiting'] }),
      issue(6, { labels: ['epic'] }),
      issue(7),
      issue(8, { opened: '2026-01-01T00:00:00Z' }),
      issue(9, { closed: true, closedAt: '2026-01-13T00:00:00Z', notPlanned: true }),
    ];
    const pulls = [
      pull(20, {
        state: 'merged',
        closes: [3],
        opened: '2026-01-02T00:00:00Z',
        mergedAt: '2026-01-12T00:00:00Z',
      }),
      pull(21, { closes: [8], opened: '2026-01-04T00:00:00Z' }),
      pull(22, { draft: true, opened: '2026-01-06T00:00:00Z' }),
      pull(23, {
        state: 'merged',
        opened: '2026-01-07T00:00:00Z',
        mergedAt: '2026-01-08T00:00:00Z',
      }),
    ];
    const board = makeBoard(source({ plan, issues, pulls }), NOW);
    expect(board.started.map((piece) => [piece.kind, piece.number])).toEqual([
      ['pull', 23],
      ['pull', 22],
      ['issue', 4],
      ['issue', 8],
      ['issue', 1],
      ['issue', 3],
    ]);
    expect(board.started.find((piece) => piece.number === 1)).toMatchObject({
      at: '2026-01-03T00:00:00Z',
      epic: 'Access',
    });
    expect(board.started.find((piece) => piece.number === 3)).toMatchObject({
      at: '2026-01-02T00:00:00Z',
      epic: 'Access',
    });
    expect(board.started.find((piece) => piece.number === 23)).toMatchObject({
      kind: 'pull',
      at: '2026-01-07T00:00:00Z',
      epic: null,
    });
    expect(board.started.some((piece) => piece.number === 2)).toBe(false);
    expect(board.started.some((piece) => piece.number === 5)).toBe(false);
    expect(board.started.some((piece) => piece.number === 6)).toBe(false);
    expect(board.started.some((piece) => piece.number === 7)).toBe(false);
    expect(board.started.some((piece) => piece.number === 9)).toBe(false);
    expect(board.started.some((piece) => piece.kind === 'pull' && piece.number === 21)).toBe(false);
  });
});
