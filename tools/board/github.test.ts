import { describe, expect, it } from 'vitest';
import { QUERY, readAll, readPage } from './github.ts';

function issueNode(number: number, more: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    number,
    title: `Issue ${number}`,
    body: `Body ${number}`,
    authorAssociation: 'OWNER',
    state: 'OPEN',
    stateReason: null,
    createdAt: '2026-01-01T00:00:00Z',
    closedAt: null,
    url: `https://github.com/o/r/issues/${number}`,
    labels: { nodes: [] },
    milestone: null,
    parent: null,
    timelineItems: { nodes: [] },
    ...more,
  };
}

function pullNode(number: number, more: Record<string, unknown> = {}): Record<string, unknown> {
  return {
    number,
    title: `Pull ${number}`,
    state: 'OPEN',
    isDraft: false,
    createdAt: '2026-01-02T00:00:00Z',
    mergedAt: null,
    url: `https://github.com/o/r/pull/${number}`,
    headRefName: `branch-${number}`,
    isCrossRepository: false,
    closingIssuesReferences: { nodes: [] },
    mergeCommit: null,
    ...more,
  };
}

interface PageData {
  readonly issues?: readonly Record<string, unknown>[];
  readonly pulls?: readonly Record<string, unknown>[];
  readonly moreIssues?: string | null;
  readonly morePulls?: string | null;
}

function answer(data: PageData): string {
  const moreIssues = data.moreIssues ?? null;
  const morePulls = data.morePulls ?? null;
  return JSON.stringify({
    data: {
      repository: {
        issues: {
          pageInfo: { hasNextPage: moreIssues !== null, endCursor: moreIssues },
          nodes: data.issues ?? [],
        },
        pullRequests: {
          pageInfo: { hasNextPage: morePulls !== null, endCursor: morePulls },
          nodes: data.pulls ?? [],
        },
      },
    },
  });
}

describe('QUERY', () => {
  it('asks for issues, pull requests, labels, milestones, parents and closing issues', () => {
    expect(QUERY).toContain('issues(first:100,after:$issuesAfter)');
    expect(QUERY).toContain('pullRequests(first:100,after:$pullsAfter)');
    expect(QUERY).toContain('stateReason');
    expect(QUERY).toContain('authorAssociation');
    expect(QUERY).toContain('parent{number}');
    expect(QUERY).toContain('closingIssuesReferences(first:20)');
    expect(QUERY).toContain(
      'timelineItems(itemTypes:[LABELED_EVENT],first:100){nodes{... on LabeledEvent{createdAt label{name}}}}',
    );
    expect(QUERY).toContain('mergeCommit{oid messageHeadline}');
  });
});

describe('readPage', () => {
  it('reads issues with their state, labels, milestone and parent', () => {
    const page = readPage(
      answer({
        issues: [
          issueNode(1, {
            state: 'CLOSED',
            stateReason: 'NOT_PLANNED',
            closedAt: '2026-01-05T00:00:00Z',
            labels: { nodes: [{ name: 'epic' }, { name: 'waiting' }] },
            milestone: { title: 'v0.1' },
            parent: { number: 90 },
            timelineItems: {
              nodes: [
                {},
                { label: null },
                { createdAt: '2026-01-04T00:00:00Z', label: { name: 'waiting' } },
                { createdAt: '2026-01-03T00:00:00Z', label: { name: 'in progress' } },
                { createdAt: '2026-01-02T00:00:00Z', label: { name: 'in progress' } },
              ],
            },
          }),
          issueNode(2, { stateReason: 'DUPLICATE', authorAssociation: 'NONE' }),
          issueNode(3, { stateReason: 'COMPLETED', authorAssociation: 'MEMBER' }),
          issueNode(4, { authorAssociation: 'COLLABORATOR' }),
        ],
      }),
    );
    expect(page.issues[0]).toEqual({
      number: 1,
      title: 'Issue 1',
      body: 'Body 1',
      url: 'https://github.com/o/r/issues/1',
      closed: true,
      notPlanned: true,
      trusted: true,
      opened: '2026-01-01T00:00:00Z',
      closedAt: '2026-01-05T00:00:00Z',
      labels: ['epic', 'waiting'],
      milestone: 'v0.1',
      parent: 90,
      started: '2026-01-02T00:00:00Z',
    });
    expect(page.issues[1]?.notPlanned).toBe(true);
    expect(page.issues[2]?.notPlanned).toBe(false);
    expect(page.issues[2]?.closed).toBe(false);
    expect(page.issues[0]?.trusted).toBe(true);
    expect(page.issues[1]?.trusted).toBe(false);
    expect(page.issues[2]?.trusted).toBe(true);
    expect(page.issues[3]?.trusted).toBe(true);
  });

  it('reads pull requests with their state, branch, outside flag and closed issues', () => {
    const page = readPage(
      answer({
        pulls: [
          pullNode(10, { isDraft: true }),
          pullNode(11, {
            state: 'MERGED',
            mergedAt: '2026-01-03T00:00:00Z',
            isCrossRepository: true,
            closingIssuesReferences: { nodes: [{ number: 1 }, { number: 2 }] },
            mergeCommit: {
              oid: 'abc123',
              messageHeadline: 'Merge pull request #42 from o/r/branch',
            },
          }),
          pullNode(12, { state: 'CLOSED' }),
          pullNode(13, {
            state: 'MERGED',
            mergedAt: '2026-01-04T00:00:00Z',
            mergeCommit: { oid: 'def456', messageHeadline: "Merge branch 'main'" },
          }),
        ],
      }),
    );
    expect(page.pulls[0]).toEqual({
      number: 10,
      title: 'Pull 10',
      url: 'https://github.com/o/r/pull/10',
      state: 'open',
      draft: true,
      opened: '2026-01-02T00:00:00Z',
      mergedAt: null,
      branch: 'branch-10',
      outside: false,
      closes: [],
      merge: null,
    });
    expect(page.pulls[1]?.state).toBe('merged');
    expect(page.pulls[1]?.outside).toBe(true);
    expect(page.pulls[1]?.closes).toEqual([1, 2]);
    expect(page.pulls[1]?.merge).toEqual({ commit: 'abc123', by: 42 });
    expect(page.pulls[2]?.state).toBe('closed');
    expect(page.pulls[3]?.merge).toEqual({ commit: 'def456', by: null });
  });

  it('reads the started time from the earliest in progress label, tolerating missing labels', () => {
    const page = readPage(answer({ issues: [issueNode(5)] }));
    expect(page.issues[0]?.started).toBeNull();
    const labelled = readPage(
      answer({
        issues: [
          issueNode(6, {
            timelineItems: {
              nodes: [
                { label: { name: 'waiting' }, createdAt: '2026-01-01T00:00:00Z' },
                { label: { name: 'in progress' }, createdAt: '2026-01-05T00:00:00Z' },
                { label: { name: 'in progress' }, createdAt: '2026-01-03T00:00:00Z' },
              ],
            },
          }),
        ],
      }),
    );
    expect(labelled.issues[0]?.started).toBe('2026-01-03T00:00:00Z');
  });

  it('gives the next cursors only when there is a next page', () => {
    const page = readPage(answer({ moreIssues: 'cursor-i', morePulls: 'cursor-p' }));
    expect(page.moreIssues).toBe('cursor-i');
    expect(page.morePulls).toBe('cursor-p');
    const last = readPage(answer({}));
    expect(last.moreIssues).toBeNull();
    expect(last.morePulls).toBeNull();
  });

  it('throws clear errors when the shape is wrong', () => {
    expect(() => readPage('not json')).toThrow(/not JSON/);
    expect(() => readPage('{}')).toThrow(/data/);
    expect(() => readPage(JSON.stringify({ data: {} }))).toThrow(/repository/);
    expect(() => readPage(answer({ issues: [issueNode(1, { title: 5 })] }))).toThrow(/title/);
    expect(() => readPage(answer({ issues: [issueNode(1, { number: 'x' })] }))).toThrow(/number/);
    expect(() =>
      readPage(answer({ issues: [issueNode(1, { labels: { nodes: 'none' } })] })),
    ).toThrow(/list/);
    expect(() => readPage(answer({ pulls: [pullNode(1, { state: 'SOMETHING' })] }))).toThrow(
      /not known/,
    );
    expect(() => readPage(answer({ pulls: [pullNode(1, { isDraft: 'yes' })] }))).toThrow(/isDraft/);
    const noCursor = JSON.stringify({
      data: {
        repository: {
          issues: {
            pageInfo: { hasNextPage: true, endCursor: null },
            nodes: [],
          },
          pullRequests: {
            pageInfo: { hasNextPage: false, endCursor: null },
            nodes: [],
          },
        },
      },
    });
    expect(() => readPage(noCursor)).toThrow(/cursor/);
    expect(() => readPage(JSON.stringify({ errors: [{ message: 'rate limited' }] }))).toThrow(
      /GitHub said: rate limited/,
    );
  });
});

describe('readAll', () => {
  interface Call {
    readonly issuesAfter: string | null;
    readonly pullsAfter: string | null;
  }

  it('follows both cursors, asks a finished list again from its last cursor and drops doubles', async () => {
    const pages = [
      answer({
        issues: [issueNode(1)],
        pulls: [pullNode(10)],
        moreIssues: 'i1',
        morePulls: 'p1',
      }),
      answer({
        issues: [issueNode(2)],
        pulls: [pullNode(11)],
        morePulls: 'p2',
      }),
      answer({
        issues: [issueNode(2)],
        pulls: [pullNode(12)],
      }),
    ];
    const calls: Call[] = [];
    const all = await readAll((issuesAfter, pullsAfter) => {
      calls.push({ issuesAfter, pullsAfter });
      const page = pages[calls.length - 1];
      if (page === undefined) {
        throw new Error('The test asked for one page too many.');
      }
      return Promise.resolve(page);
    });
    expect(calls).toEqual([
      { issuesAfter: null, pullsAfter: null },
      { issuesAfter: 'i1', pullsAfter: 'p1' },
      { issuesAfter: 'i1', pullsAfter: 'p2' },
    ]);
    expect(all.issues.map((issue) => issue.number)).toEqual([1, 2]);
    expect(all.pulls.map((pull) => pull.number)).toEqual([10, 11, 12]);
  });

  it('asks once when both lists fit on one page', async () => {
    let calls = 0;
    const all = await readAll(() => {
      calls += 1;
      return Promise.resolve(answer({ issues: [issueNode(1)], pulls: [pullNode(2)] }));
    });
    expect(calls).toBe(1);
    expect(all.issues).toHaveLength(1);
    expect(all.pulls).toHaveLength(1);
  });

  it('stops when GitHub repeats a cursor', async () => {
    await expect(readAll(() => Promise.resolve(answer({ moreIssues: 'same' })))).rejects.toThrow(
      /same issues cursor/,
    );
  });
});
