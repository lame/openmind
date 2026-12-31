/** One question of the finish line of v0.1, from the plan's table. */
export interface Check {
  readonly n: number;
  readonly question: string;
  readonly today: string;
  readonly built: boolean;
  readonly proven: boolean;
  readonly issues: readonly number[];
}

/** One epic row of the plan, with the issues and pulls named in its section. */
export interface PlanEpic {
  readonly n: number;
  readonly name: string;
  readonly goal: string;
  readonly state: string;
  readonly when: string;
  readonly inV01: boolean;
  readonly issue: number;
  readonly pulls: readonly number[];
  readonly issues: readonly number[];
}

/** What the board needs from docs/plan.md. */
export interface Plan {
  readonly checks: readonly Check[];
  readonly epics: readonly PlanEpic[];
  readonly problems: readonly string[];
}

/** A markdown table found in a section. */
interface Table {
  readonly header: readonly string[];
  readonly rows: readonly (readonly string[])[];
}

const LINK = /\[[^\]]*\]\(([^)\s]*)\)/g;

function trailingSlashes(text: string): number {
  let count = 0;
  for (let at = text.length - 1; at >= 0 && text[at] === '\\'; at -= 1) {
    count += 1;
  }
  return count;
}

function stripOuterPipes(line: string): string {
  let text = line.trim();
  if (text.startsWith('|')) {
    text = text.slice(1);
  }
  if (text.endsWith('|') && trailingSlashes(text.slice(0, -1)) % 2 === 0) {
    text = text.slice(0, -1);
  }
  return text;
}

function cells(line: string): readonly string[] {
  const result: string[] = [];
  let cell = '';
  for (const char of stripOuterPipes(line)) {
    const escaped = char === '|' && trailingSlashes(cell) % 2 === 1;
    if (escaped) {
      cell = `${cell.slice(0, -1)}|`;
    } else if (char === '|') {
      result.push(cell.trim());
      cell = '';
    } else {
      cell += char;
    }
  }
  result.push(cell.trim());
  return result;
}

function isSeparator(cellsList: readonly string[]): boolean {
  return cellsList.length > 0 && cellsList.every((cell) => /^:?-{1,}:?$/.test(cell));
}

function isHeading(line: string, level: number): boolean {
  const hashes = '#'.repeat(level);
  return line.startsWith(`${hashes} `) && !line.startsWith(`${hashes}#`);
}

function sectionLines(lines: readonly string[], marker: string): readonly string[] | null {
  const at = lines.findIndex((line) => line.startsWith(marker));
  if (at === -1) {
    return null;
  }
  const rest = lines.slice(at + 1);
  const end = rest.findIndex((line) => isHeading(line, 2));
  return end === -1 ? rest : rest.slice(0, end);
}

function tableHeader(lines: readonly string[], at: number): readonly string[] | null {
  const line = lines[at] ?? '';
  const next = lines[at + 1] ?? '';
  if (!line.trim().startsWith('|') || !next.trim().startsWith('|')) {
    return null;
  }
  const header = cells(line);
  return isSeparator(cells(next)) ? header : null;
}

function tableRows(lines: readonly string[], from: number): readonly (readonly string[])[] {
  const rows: string[][] = [];
  for (let row = from; row < lines.length; row += 1) {
    const text = lines[row] ?? '';
    if (!text.trim().startsWith('|')) {
      break;
    }
    rows.push([...cells(text)]);
  }
  return rows;
}

function findTable(lines: readonly string[], names: readonly string[]): Table | null {
  for (let at = 0; at + 1 < lines.length; at += 1) {
    const header = tableHeader(lines, at);
    if (header !== null && names.every((name) => header.includes(name))) {
      return { header, rows: tableRows(lines, at + 2) };
    }
  }
  return null;
}

/** Turns markdown links into their text, and drops emphasis and code marks. */
export function plain(text: string): string {
  return text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/\*\*/g, '')
    .replace(/`/g, '')
    .trim();
}

function linkNumbers(text: string, kind: 'issues' | 'pull'): readonly number[] {
  const found: number[] = [];
  for (const match of text.matchAll(LINK)) {
    const url = match[1] ?? '';
    const number = new RegExp(`/${kind}/(\\d+)$`).exec(url);
    if (number?.[1] !== undefined) {
      const value = Number(number[1]);
      if (!found.includes(value)) {
        found.push(value);
      }
    }
  }
  return found;
}

function doneParagraph(lines: readonly string[]): string {
  const at = lines.findIndex((line) => line.trim().startsWith('**Done:**'));
  if (at === -1) {
    return '';
  }
  const paragraph: string[] = [];
  for (let index = at; index < lines.length; index += 1) {
    const line = lines[index] ?? '';
    if (line.trim() === '') {
      break;
    }
    paragraph.push(line);
  }
  return paragraph.join('\n');
}

interface PullLink {
  readonly number: number;
  readonly start: number;
  readonly end: number;
}

function pullLinks(text: string): readonly PullLink[] {
  const found: PullLink[] = [];
  for (const match of text.matchAll(LINK)) {
    const url = match[1] ?? '';
    const number = /\/pull\/(\d+)$/.exec(url);
    if (number?.[1] === undefined) {
      continue;
    }
    found.push({
      number: Number(number[1]),
      start: match.index,
      end: match.index + match[0].length,
    });
  }
  return found;
}

function addRange(into: number[], from: number, to: number): void {
  const low = Math.min(from, to);
  const high = Math.max(from, to);
  for (let value = low; value <= high; value += 1) {
    if (!into.includes(value)) {
      into.push(value);
    }
  }
}

function pullNumbers(text: string): readonly number[] {
  const links = pullLinks(text);
  const found: number[] = [];
  for (let index = 0; index < links.length; index += 1) {
    const link = links[index];
    const previous = links[index - 1];
    if (link === undefined) {
      continue;
    }
    const between = previous === undefined ? '' : text.slice(previous.end, link.start);
    if (previous !== undefined && /^\s+to\s+$/.test(between)) {
      addRange(found, previous.number, link.number);
    } else if (!found.includes(link.number)) {
      found.push(link.number);
    }
  }
  return found;
}

function listIssues(lines: readonly string[]): readonly number[] {
  const found: number[] = [];
  for (const line of lines) {
    if (!/^\s*[-*]\s+/.test(line)) {
      continue;
    }
    for (const number of linkNumbers(line, 'issues')) {
      if (!found.includes(number)) {
        found.push(number);
      }
    }
  }
  return found;
}

function epicSections(lines: readonly string[]): ReadonlyMap<number, readonly string[]> {
  const sections = new Map<number, readonly string[]>();
  for (let at = 0; at < lines.length; at += 1) {
    const line = lines[at] ?? '';
    const heading = /^###\s+(\d+)\.(?:\s|$)/.exec(line);
    if (heading?.[1] === undefined) {
      continue;
    }
    const rest = lines.slice(at + 1);
    const end = rest.findIndex((candidate) => isHeading(candidate, 2) || isHeading(candidate, 3));
    sections.set(Number(heading[1]), end === -1 ? rest : rest.slice(0, end));
  }
  return sections;
}

const YES = /^Yes(?![A-Za-z0-9_])/;
const NO = /^No(?![A-Za-z0-9_])/;
const NO_BUILT = /^No\. Built(?![A-Za-z0-9_])/;
const BUILT_WORDS = /^No\W+built/i;

function checkFrom(row: readonly string[], header: readonly string[], problems: string[]): Check {
  const value = (name: string): string => row[header.indexOf(name)] ?? '';
  const n = Number(plain(value('#')));
  const today = plain(value('Today'));
  const proven = YES.test(today);
  const startsNo = NO.test(today);
  const built = proven || NO_BUILT.test(today);
  if (!proven && !startsNo) {
    problems.push(`Check ${n} starts with neither Yes nor No, so it counts as not built.`);
  } else if (!built && startsNo && BUILT_WORDS.test(today)) {
    problems.push(
      `Check ${n} says built in other words than "No. Built", so it counts as not built.`,
    );
  }
  return {
    n,
    question: plain(value('Question')),
    today,
    built,
    proven,
    issues: linkNumbers(value('Issue'), 'issues'),
  };
}

function brokenCheck(row: readonly string[], header: readonly string[]): Check {
  const value = (name: string): string => row[header.indexOf(name)] ?? '';
  return {
    n: Number(plain(value('#'))),
    question: plain(value('Question')),
    today: plain(value('Today')),
    built: false,
    proven: false,
    issues: linkNumbers(value('Issue'), 'issues'),
  };
}

function readChecks(lines: readonly string[] | null, problems: string[]): readonly Check[] {
  const names = ['#', 'Question', 'Today', 'Issue'];
  const table = lines === null ? null : findTable(lines, names);
  if (table === null) {
    return [];
  }
  const checks: Check[] = [];
  for (const row of table.rows) {
    if (row.length !== table.header.length) {
      problems.push(
        `Row ${plain(row[0] ?? '')} of the finish line has ${row.length} cells and not ${table.header.length}.`,
      );
      checks.push(brokenCheck(row, table.header));
    } else {
      checks.push(checkFrom(row, table.header, problems));
    }
  }
  return checks;
}

const EPIC_NAMES = ['#', 'Epic', 'Goal', 'State', 'v0.1 or later', 'Issue'];

function epicFrom(
  row: readonly string[],
  header: readonly string[],
  sections: ReadonlyMap<number, readonly string[]>,
): PlanEpic {
  const value = (name: string): string => row[header.indexOf(name)] ?? '';
  const n = Number(plain(value('#')));
  const when = plain(value('v0.1 or later'));
  const section = sections.get(n) ?? [];
  return {
    n,
    name: plain(value('Epic')),
    goal: plain(value('Goal')),
    state: plain(value('State')),
    when,
    inV01: when.startsWith('v0.1'),
    issue: linkNumbers(value('Issue'), 'issues')[0] ?? 0,
    pulls: pullNumbers(doneParagraph(section)),
    issues: listIssues(section),
  };
}

function readEpics(
  lines: readonly string[],
  epicLines: readonly string[] | null,
  problems: string[],
): readonly PlanEpic[] {
  const table = epicLines === null ? null : findTable(epicLines, EPIC_NAMES);
  if (table === null) {
    return [];
  }
  const sections = epicSections(lines);
  const epics: PlanEpic[] = [];
  for (const row of table.rows) {
    if (row.length !== table.header.length) {
      problems.push(
        `Row ${plain(row[0] ?? '')} of the epics has ${row.length} cells and not ${table.header.length}.`,
      );
    }
    const epic = epicFrom(row, table.header, sections);
    if (epic.issue === 0) {
      problems.push(`Epic ${epic.n} names no issue.`);
    }
    if (!sections.has(epic.n)) {
      problems.push(`Epic ${epic.n} has no section in the plan.`);
    }
    epics.push(epic);
  }
  return epics;
}

/** Reads the finish line, the epics and their done lists from the plan's markdown. */
export function readPlan(markdown: string): Plan {
  const lines = markdown.split(/\r?\n/);
  const problems: string[] = [];
  const finish = sectionLines(lines, '## The finish line for v0.1');
  const checks = readChecks(finish, problems);
  if (checks.length === 0) {
    problems.push("The finish line's table was not found in the plan.");
  }
  const epicLines = sectionLines(lines, '## The epics');
  const epics = readEpics(lines, epicLines, problems);
  if (epics.length === 0) {
    problems.push('The table of epics was not found in the plan.');
  }
  return { checks, epics, problems };
}
