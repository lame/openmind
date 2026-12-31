import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { plain, readPlan } from './plan.ts';

const CHECK_TABLE = `| # | Question | Today | Issue |
|---|---|---|---|
| 1 | Has [it](https://example.test/a) \`run\`? | Yes, seen for real | [#11](https://github.com/o/r/issues/11), [#12](https://github.com/o/r/issues/12) |
| 2 | Is **it** built? | No. Built, never run | [#11](https://github.com/o/r/issues/11) |
| 3 | Is it compared? | No. The comparison is built. **To build** | [#13](https://github.com/o/r/issues/13) |
`;

const EPIC_TABLE = `| # | Epic | Goal | State | v0.1 or later | Issue |
|---|---|---|---|---|---|
| 0 | [Foundations](#0-foundations) | Safe ground | **Built** | **v0.1** | [#90](https://github.com/o/r/issues/90) |
| 1 | [Money](#1-money) | Sell things | In progress | Later. What is built comes along | [#91](https://github.com/o/r/issues/91) |
`;

const DEFAULT_REST = `### 0. Foundations

**Done:** Nothing.

### 1. Money

**Done:** Nothing.
`;

function planText(finish: string, epics: string, rest = DEFAULT_REST): string {
  return `# Work plan\n\n## The finish line for v0.1\n\nSome words.\n\n${finish}\n\n## The epics\n\n${epics}\n\n## The rest\n\n${rest}\n`;
}

describe('plain', () => {
  it('turns links into text and drops emphasis and code marks', () => {
    expect(plain('a [b](https://example.test/x) **c** `d`')).toBe('a b c d');
  });
});

describe('readPlan checks', () => {
  it('reads the finish line table and finds columns by header name', () => {
    const reordered = `| Today | # | Issue | Question |
|---|---|---|---|
| Yes | 1 | [#11](https://github.com/o/r/issues/11) | Seen? |
`;
    const plan = readPlan(planText(reordered, EPIC_TABLE));
    expect(plan.checks).toEqual([
      {
        n: 1,
        question: 'Seen?',
        today: 'Yes',
        built: true,
        proven: true,
        issues: [11],
      },
    ]);
    expect(plan.problems).toEqual([]);
  });

  it('reads built, proven and not built, and ignores other tables in the section', () => {
    const other = `| Item | Side | Reason |
|---|---|---|
| Something | Later | Because |
`;
    const plan = readPlan(planText(`${other}\n${CHECK_TABLE}`, EPIC_TABLE));
    expect(plan.checks.map((check) => [check.built, check.proven])).toEqual([
      [true, true],
      [true, false],
      [false, false],
    ]);
    expect(plan.checks[0]?.question).toBe('Has it run?');
    expect(plan.checks[0]?.issues).toEqual([11, 12]);
    expect(plan.checks[1]?.issues).toEqual([11]);
    expect(plan.checks[2]?.today).toBe('No. The comparison is built. To build');
    expect(plan.problems).toEqual([]);
  });

  it('does not count No. Built as a whole word when letters follow, and reports other starts', () => {
    const table = `| # | Question | Today | Issue |
|---|---|---|---|
| 1 | Built up? | No. Builtup | [#1](https://github.com/o/r/issues/1) |
| 2 | Built else? | No. Built else | [#2](https://github.com/o/r/issues/2) |
| 3 | Strange? | Maybe | [#3](https://github.com/o/r/issues/3) |
`;
    const plan = readPlan(planText(table, EPIC_TABLE));
    expect(plan.checks.map((check) => check.built)).toEqual([false, true, false]);
    expect(plan.problems).toEqual([
      'Check 1 says built in other words than "No. Built", so it counts as not built.',
      'Check 3 starts with neither Yes nor No, so it counts as not built.',
    ]);
  });

  it('needs Yes and No as whole words and names other ways of saying built', () => {
    const table = `| # | Question | Today | Issue |
|---|---|---|---|
| 1 | Yesterday? | Yesir | [#1](https://github.com/o/r/issues/1) |
| 2 | Nobody? | Nobody knows | [#2](https://github.com/o/r/issues/2) |
| 3 | Other words? | No, built but not run | [#3](https://github.com/o/r/issues/3) |
| 4 | Plain built? | No. Built, never run | [#4](https://github.com/o/r/issues/4) |
| 5 | Yes word? | Yes, for real | [#5](https://github.com/o/r/issues/5) |
`;
    const plan = readPlan(planText(table, EPIC_TABLE));
    expect(plan.checks.map((check) => [check.built, check.proven])).toEqual([
      [false, false],
      [false, false],
      [false, false],
      [true, false],
      [true, true],
    ]);
    expect(plan.problems).toEqual([
      'Check 1 starts with neither Yes nor No, so it counts as not built.',
      'Check 2 starts with neither Yes nor No, so it counts as not built.',
      'Check 3 says built in other words than "No. Built", so it counts as not built.',
    ]);
  });

  it('splits cells only at unescaped pipes and turns escaped pipes into pipes', () => {
    const table = `| # | Question | Today | Issue |
|---|---|---|---|
| 1 | Is a \\| b true? | No. Built | [#1](https://github.com/o/r/issues/1) |
`;
    const plan = readPlan(planText(table, EPIC_TABLE));
    expect(plan.checks[0]?.question).toBe('Is a | b true?');
    expect(plan.problems).toEqual([]);
  });

  it('reports a finish line row with the wrong number of cells as neither built nor proven', () => {
    const table = `| # | Question | Today | Issue |
|---|---|---|---|
| 2 | Extra cell? | Yes, really | [#2](https://github.com/o/r/issues/2) | extra |
| 3 | Too few? | Yes |
`;
    const plan = readPlan(planText(table, EPIC_TABLE));
    expect(plan.problems).toEqual([
      'Row 2 of the finish line has 5 cells and not 4.',
      'Row 3 of the finish line has 3 cells and not 4.',
    ]);
    expect(plan.checks.map((check) => [check.n, check.built, check.proven])).toEqual([
      [2, false, false],
      [3, false, false],
    ]);
  });

  it('reports when the finish line table is missing', () => {
    const plan = readPlan(planText('No table here.', EPIC_TABLE));
    expect(plan.checks).toEqual([]);
    expect(plan.problems).toContain("The finish line's table was not found in the plan.");
  });
});

describe('readPlan epics', () => {
  const rest = `## What is done and what is open

### 0. Foundations

**Done:** Checks ([#2](https://github.com/o/r/pull/2) to [#7](https://github.com/o/r/pull/7), [#21](https://github.com/o/r/pull/21)). More
([#25](https://github.com/o/r/pull/25), [#25](https://github.com/o/r/pull/25)).

**Open:**

- [#107](https://github.com/o/r/issues/107) Small things
- [#108](https://github.com/o/r/issues/108) A big backup

**Later:**

- [#109](https://github.com/o/r/issues/109) Play a day

### 1. Money

**Done:** Nothing yet.

**Open:**

- [#111](https://github.com/o/r/issues/111) Card reader

### 2. Another

**Done:** One thing ([#30](https://github.com/o/r/pull/30)).

**Open:**

- [#112](https://github.com/o/r/issues/112) More
`;

  it('reads epic rows and keeps columns by header name', () => {
    const plan = readPlan(planText(CHECK_TABLE, EPIC_TABLE, rest));
    expect(
      plan.epics.map((epic) => [epic.n, epic.name, epic.state, epic.when, epic.inV01, epic.issue]),
    ).toEqual([
      [0, 'Foundations', 'Built', 'v0.1', true, 90],
      [1, 'Money', 'In progress', 'Later. What is built comes along', false, 91],
    ]);
  });

  it('reads pulls from the Done paragraph, joins ranges and drops doubles', () => {
    const plan = readPlan(planText(CHECK_TABLE, EPIC_TABLE, rest));
    expect(plan.epics[0]?.pulls).toEqual([2, 3, 4, 5, 6, 7, 21, 25]);
    expect(plan.epics[1]?.pulls).toEqual([]);
  });

  it('reads issues from the list lines of the epic section only', () => {
    const plan = readPlan(planText(CHECK_TABLE, EPIC_TABLE, rest));
    expect(plan.epics[0]?.issues).toEqual([107, 108, 109]);
    expect(plan.epics[1]?.issues).toEqual([111]);
  });

  it('reads list lines that begin with a star as well as a dash', () => {
    const star = `### 0. Foundations

**Done:** Nothing.

**Open:**

* [#201](https://github.com/o/r/issues/201) One
- [#202](https://github.com/o/r/issues/202) Two
`;
    const plan = readPlan(planText(CHECK_TABLE, EPIC_TABLE, star));
    expect(plan.epics[0]?.issues).toEqual([201, 202]);
  });

  it('reports epics without an issue and without a section, and rows with wrong cells', () => {
    const table = `| # | Epic | Goal | State | v0.1 or later | Issue |
|---|---|---|---|---|---|
| 3 | Third | Goal | Built | v0.1 | no link here |
| 4 | Fourth | Goal | Built | v0.1 | [#94](https://github.com/o/r/issues/94) |
| 5 | Fifth | Goal | Built | v0.1 | [#95](https://github.com/o/r/issues/95) | extra |
`;
    const sections = `### 4. Fourth

**Done:** Nothing.
`;
    const plan = readPlan(planText(CHECK_TABLE, table, sections));
    expect(plan.problems).toEqual([
      'Epic 3 names no issue.',
      'Epic 3 has no section in the plan.',
      'Row 5 of the epics has 7 cells and not 6.',
      'Epic 5 has no section in the plan.',
    ]);
  });

  it('reports when the table of epics is missing', () => {
    const plan = readPlan(planText(CHECK_TABLE, 'No table here.', rest));
    expect(plan.epics).toEqual([]);
    expect(plan.problems).toContain('The table of epics was not found in the plan.');
  });
});

describe('the real plan', () => {
  const markdown = readFileSync('docs/plan.md', 'utf8');
  const plan = readPlan(markdown);

  it('reads the real docs/plan.md without problems', () => {
    expect(plan.problems).toEqual([]);
  });

  it('has checks, each with an issue', () => {
    expect(plan.checks.length).toBeGreaterThan(0);
    expect(plan.checks.every((check) => check.issues.length > 0)).toBe(true);
  });

  it('has epics of v0.1, each with an issue', () => {
    expect(plan.epics.some((epic) => epic.inV01)).toBe(true);
    expect(plan.epics.every((epic) => epic.issue > 0)).toBe(true);
  });
});
