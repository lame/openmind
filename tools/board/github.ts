import { isFields, isList, parseJson, type Fields, type Json } from '../../deploy/src/json.ts';

/** The GraphQL query that reads all issues and pull requests of the repository. */
export const QUERY =
  'query($owner:String!,$name:String!,$issuesAfter:String,$pullsAfter:String){repository(owner:$owner,name:$name){issues(first:100,after:$issuesAfter){pageInfo{hasNextPage endCursor} nodes{number title body authorAssociation state stateReason createdAt closedAt url labels(first:20){nodes{name}} milestone{title} parent{number} timelineItems(itemTypes:[LABELED_EVENT],first:100){nodes{... on LabeledEvent{createdAt label{name}}}}}} pullRequests(first:100,after:$pullsAfter){pageInfo{hasNextPage endCursor} nodes{number title state isDraft createdAt mergedAt url headRefName isCrossRepository mergeCommit{oid messageHeadline} closingIssuesReferences(first:20){nodes{number}}}}}}';

/** An issue as the GitHub query returns it. */
export interface Issue {
  readonly number: number;
  readonly title: string;
  readonly body: string;
  readonly url: string;
  readonly closed: boolean;
  readonly notPlanned: boolean;
  readonly trusted: boolean;
  readonly started: string | null;
  readonly opened: string;
  readonly closedAt: string | null;
  readonly labels: readonly string[];
  readonly milestone: string | null;
  readonly parent: number | null;
}

/** A pull request as the GitHub query returns it. */
export interface Pull {
  readonly number: number;
  readonly title: string;
  readonly url: string;
  readonly state: 'open' | 'merged' | 'closed';
  readonly draft: boolean;
  readonly opened: string;
  readonly mergedAt: string | null;
  readonly branch: string;
  readonly outside: boolean;
  readonly closes: readonly number[];
  readonly merge: { readonly commit: string; readonly by: number | null } | null;
}

/** One page of the GitHub answer. */
export interface Page {
  readonly issues: readonly Issue[];
  readonly pulls: readonly Pull[];
  readonly moreIssues: string | null;
  readonly morePulls: string | null;
}

function fail(message: string): never {
  throw new Error(message);
}

function object(value: Json | undefined, what: string): Fields {
  if (value === undefined || !isFields(value)) {
    return fail(`${what} must be an object.`);
  }
  return value;
}

function field(fields: Fields, key: string, what: string): Json {
  const value = fields[key];
  if (value === undefined) {
    return fail(`${what} has no ${key}.`);
  }
  return value;
}

function text(value: Json | undefined, what: string): string {
  if (typeof value !== 'string') {
    return fail(`${what} must be a string.`);
  }
  return value;
}

function number(value: Json | undefined, what: string): number {
  if (typeof value !== 'number' || !Number.isFinite(value)) {
    return fail(`${what} must be a number.`);
  }
  return value;
}

function flag(value: Json | undefined, what: string): boolean {
  if (typeof value !== 'boolean') {
    return fail(`${what} must be true or false.`);
  }
  return value;
}

function nullableText(value: Json | undefined, what: string): string | null {
  if (value === null) {
    return null;
  }
  return text(value, what);
}

function list(value: Json | undefined, what: string): readonly Json[] {
  if (value === undefined || !isList(value)) {
    return fail(`${what} must be a list.`);
  }
  return value;
}

function nodeList(value: Json | undefined, what: string): readonly Fields[] {
  const connection = object(value, what);
  return list(field(connection, 'nodes', what), `${what}.nodes`).map((node) =>
    object(node, `${what}.nodes`),
  );
}

function labels(node: Fields): readonly string[] {
  const nodes = nodeList(field(node, 'labels', 'The issue'), 'labels');
  return nodes.map((label) => text(field(label, 'name', 'A label'), 'A label name'));
}

function milestone(node: Fields): string | null {
  const value = field(node, 'milestone', 'The issue');
  if (value === null) {
    return null;
  }
  return text(field(object(value, 'The milestone'), 'title', 'The milestone'), 'Milestone title');
}

function parent(node: Fields): number | null {
  const value = field(node, 'parent', 'The issue');
  if (value === null) {
    return null;
  }
  return number(field(object(value, 'The parent'), 'number', 'The parent'), 'Parent number');
}

function started(node: Fields, what: string): string | null {
  const events = nodeList(field(node, 'timelineItems', what), `${what} timelineItems`);
  let earliest: string | null = null;
  for (const event of events) {
    const labelValue = event['label'];
    if (labelValue === undefined || labelValue === null) {
      continue;
    }
    const label = object(labelValue, `${what} label`);
    const name = text(field(label, 'name', `${what} label`), `${what} label name`);
    if (name !== 'in progress') {
      continue;
    }
    const createdAt = text(
      field(event, 'createdAt', `${what} timeline event`),
      `${what} timeline createdAt`,
    );
    if (earliest === null || Date.parse(createdAt) < Date.parse(earliest)) {
      earliest = createdAt;
    }
  }
  return earliest;
}

function mergeOf(node: Fields, what: string): Pull['merge'] {
  const value = field(node, 'mergeCommit', what);
  if (value === null) {
    return null;
  }
  const merge = object(value, `${what} mergeCommit`);
  const commit = text(field(merge, 'oid', `${what} mergeCommit`), `${what} merge commit`);
  const headline = text(
    field(merge, 'messageHeadline', `${what} mergeCommit`),
    `${what} merge headline`,
  );
  const matched = /^Merge pull request #(\d+) /.exec(headline);
  return { commit, by: matched?.[1] === undefined ? null : Number(matched[1]) };
}

function readIssue(value: Json): Issue {
  const node = object(value, 'An issue');
  const numberValue = number(field(node, 'number', 'An issue'), 'Issue number');
  const what = `Issue ${numberValue}`;
  const state = text(field(node, 'state', what), `${what} state`);
  const reason = nullableText(field(node, 'stateReason', what), `${what} state reason`);
  const association = text(field(node, 'authorAssociation', what), `${what} authorAssociation`);
  return {
    number: numberValue,
    title: text(field(node, 'title', what), `${what} title`),
    body: text(field(node, 'body', what), `${what} body`),
    url: text(field(node, 'url', what), `${what} url`),
    closed: state === 'CLOSED',
    notPlanned: reason === 'NOT_PLANNED' || reason === 'DUPLICATE',
    trusted: association === 'OWNER' || association === 'MEMBER' || association === 'COLLABORATOR',
    started: started(node, what),
    opened: text(field(node, 'createdAt', what), `${what} createdAt`),
    closedAt: nullableText(field(node, 'closedAt', what), `${what} closedAt`),
    labels: labels(node),
    milestone: milestone(node),
    parent: parent(node),
  };
}

function pullState(state: string, mergedAt: string | null, what: string): Pull['state'] {
  if (state === 'MERGED' || mergedAt !== null) {
    return 'merged';
  }
  if (state === 'OPEN') {
    return 'open';
  }
  if (state === 'CLOSED') {
    return 'closed';
  }
  return fail(`${what} state ${state} is not known.`);
}

function closes(node: Fields, what: string): readonly number[] {
  const nodes = nodeList(
    field(node, 'closingIssuesReferences', what),
    `${what} closingIssuesReferences`,
  );
  return nodes.map((issue) => number(field(issue, 'number', 'A closed issue'), 'Issue number'));
}

function readPull(value: Json): Pull {
  const node = object(value, 'A pull request');
  const numberValue = number(field(node, 'number', 'A pull request'), 'Pull request number');
  const what = `Pull request ${numberValue}`;
  const mergedAt = nullableText(field(node, 'mergedAt', what), `${what} mergedAt`);
  const state = text(field(node, 'state', what), `${what} state`);
  return {
    number: numberValue,
    title: text(field(node, 'title', what), `${what} title`),
    url: text(field(node, 'url', what), `${what} url`),
    state: pullState(state, mergedAt, what),
    draft: flag(field(node, 'isDraft', what), `${what} isDraft`),
    opened: text(field(node, 'createdAt', what), `${what} createdAt`),
    mergedAt,
    branch: text(field(node, 'headRefName', what), `${what} headRefName`),
    outside: flag(field(node, 'isCrossRepository', what), `${what} isCrossRepository`),
    closes: closes(node, what),
    merge: mergeOf(node, what),
  };
}

interface Cursor {
  readonly more: string | null;
}

function pageInfo(connection: Fields, what: string): Cursor {
  const info = object(field(connection, 'pageInfo', what), `${what} pageInfo`);
  const hasNext = flag(field(info, 'hasNextPage', `${what} pageInfo`), 'hasNextPage');
  const end = nullableText(field(info, 'endCursor', `${what} pageInfo`), 'endCursor');
  if (!hasNext) {
    return { more: null };
  }
  if (end === null) {
    return fail(`${what} has a next page but no end cursor.`);
  }
  return { more: end };
}

function answerRoot(root: Fields): Fields {
  const errors = root['errors'];
  if (errors !== undefined) {
    const first = isList(errors) ? errors[0] : undefined;
    const message = isFields(first) ? first['message'] : undefined;
    return fail(
      typeof message === 'string' ? `GitHub said: ${message}` : 'GitHub answered with errors.',
    );
  }
  const data = object(field(root, 'data', 'The answer'), "The answer's data");
  return object(field(data, 'repository', 'The data'), 'The repository');
}

/** Reads the GraphQL answer of one page, and throws when its shape is wrong. */
export function readPage(answer: string): Page {
  const parsed = parseJson(answer);
  if (parsed === undefined) {
    return fail('GitHub answered with something that is not JSON.');
  }
  const repository = answerRoot(object(parsed, 'The answer'));
  const issues = object(field(repository, 'issues', 'The repository'), 'The issues');
  const pulls = object(field(repository, 'pullRequests', 'The repository'), 'The pull requests');
  return {
    issues: nodeList(issues, 'The issues').map(readIssue),
    pulls: nodeList(pulls, 'The pull requests').map(readPull),
    moreIssues: pageInfo(issues, 'The issues').more,
    morePulls: pageInfo(pulls, 'The pull requests').more,
  };
}

/** The issues and pull requests of every page, without doubles. */
export interface Everything {
  readonly issues: readonly Issue[];
  readonly pulls: readonly Pull[];
}

/** Follows both cursors until both are done, dropping items that come twice by number. */
export async function readAll(
  ask: (issuesAfter: string | null, pullsAfter: string | null) => Promise<string>,
): Promise<Everything> {
  const issues = new Map<number, Issue>();
  const pulls = new Map<number, Pull>();
  let issuesAfter: string | null = null;
  let pullsAfter: string | null = null;
  let moreIssues = true;
  let morePulls = true;
  while (moreIssues || morePulls) {
    const page = readPage(await ask(issuesAfter, pullsAfter));
    for (const issue of page.issues) {
      issues.set(issue.number, issue);
    }
    for (const pull of page.pulls) {
      pulls.set(pull.number, pull);
    }
    if (page.moreIssues !== null) {
      if (page.moreIssues === issuesAfter) {
        return fail('GitHub gave the same issues cursor twice.');
      }
      issuesAfter = page.moreIssues;
    } else {
      moreIssues = false;
    }
    if (page.morePulls !== null) {
      if (page.morePulls === pullsAfter) {
        return fail('GitHub gave the same pull requests cursor twice.');
      }
      pullsAfter = page.morePulls;
    } else {
      morePulls = false;
    }
  }
  return { issues: [...issues.values()], pulls: [...pulls.values()] };
}
