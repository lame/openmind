import { createHash } from 'node:crypto';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import type { Miniflare } from 'miniflare';
import { afterEach, beforeEach, expect, it } from 'vitest';
import { DATABASES, stepsIn } from '../../tools/upgrades/steps.ts';
import { databases, serverIn } from '../load/instance.ts';
import { at } from './studio.ts';

const KEY = 'K'.repeat(43);
const RELEASE = '2026.12.26';
const STEPS = stepsIn(DATABASES[0].list);
const OLDER = STEPS.slice(0, -1);
const COMPANY = 'https://studio.example.com';

let folder = '';
let server: Miniflare | undefined;
const sleep = async () => {
  await server?.dispose();
  server = undefined;
};
beforeEach(() => {
  folder = mkdtempSync(join(tmpdir(), 'openmind-upgrade-'));
});
afterEach(async () => {
  await sleep();
  rmSync(folder, { recursive: true });
});

function wake(hasBucket: boolean): Miniflare {
  const woken = serverIn(folder, { more: { RELEASE }, port: null, hasBucket });
  server = woken;
  return woken;
}

const sha256 = (text: string, how: 'hex' | 'base64url') =>
  createHash('sha256').update(text).digest(how);

/** The database of the company, among those of a stopped server. */
function companyFile(): string {
  const found = databases(folder).find((file) => file.includes('CompanyStore'));
  if (found === undefined) {
    throw new Error(`There is no database in ${databases(folder).join(', ')}`);
  }
  return found;
}

/** Leaves the database as the release before this one would have. */
async function fromTheReleaseBefore(): Promise<void> {
  await wake(true).dispatchFetch(`${COMPANY}/api/v1/session`);
  await sleep();
  const file = companyFile();
  rmSync(file);
  rmSync(`${file}-wal`, { force: true });
  rmSync(`${file}-shm`, { force: true });
  const database = new DatabaseSync(file);
  database.exec(`PRAGMA journal_mode = WAL;
    CREATE TABLE schema_steps (version INTEGER PRIMARY KEY, name TEXT NOT NULL, sha256 TEXT NOT NULL,
      applied_at INTEGER NOT NULL) STRICT;`);
  const note = database.prepare('INSERT INTO schema_steps VALUES (?, ?, ?, 0)');
  for (const [index, { name, sql }] of OLDER.entries()) {
    database.exec(sql);
    note.run(index + 1, name, sha256(sql, 'hex'));
  }
  database.close();
}

function stepsSeen(): unknown {
  const database = new DatabaseSync(companyFile());
  const counted = database.prepare('SELECT count(*) AS steps FROM schema_steps').get();
  database.close();
  return counted?.['steps'];
}

it('keeps the way back in the bucket before it runs the steps of a newer release', async () => {
  await fromTheReleaseBefore();
  expect(stepsSeen()).toBe(OLDER.length);
  const woken = wake(true);
  const files = await woken.getR2Bucket('FILES');
  await files.put(`upkeep/door/${sha256(KEY, 'base64url')}`, 'open');

  // All who come at once wait for the one that does it.
  const ask = () =>
    woken.dispatchFetch(`${COMPANY}/api/upkeep/state`, {
      headers: { Authorization: `Bearer ${KEY}` },
    });
  const answers = await Promise.all([ask(), ask(), ask()]);
  expect(answers.map(({ status }) => status)).toEqual([200, 200, 200]);
  const state: unknown = await answers[0].json();
  expect(state).toMatchObject({ database: 'ready', steps_here: STEPS.length });

  const { objects } = await files.list({ prefix: 'upgrades/' });
  expect(objects).toHaveLength(1);
  const kept: unknown = await (await files.get(objects[0]?.key ?? ''))?.json();
  expect(kept).toMatchObject({
    release: RELEASE,
    steps_before: OLDER.length,
    steps_after: STEPS.length,
    newest_event: null,
  });
  expect(at(kept, ['bookmark'])).toMatch(/^[0-9a-f-]{20,}$/);
  expect(at(state, ['way_back'])).toEqual(kept);
});

it('runs no step when the way back cannot be kept', async () => {
  await fromTheReleaseBefore();
  const woken = wake(false);
  for (let tries = 0; tries < 2; tries += 1) {
    const answer = await woken.dispatchFetch(`${COMPANY}/api/v1/session`);
    expect(answer.status).toBe(503);
  }
  await sleep();
  expect(stepsSeen()).toBe(OLDER.length);

  // With its bucket it goes on by itself.
  await wake(true).dispatchFetch(`${COMPANY}/api/v1/session`);
  await sleep();
  expect(stepsSeen()).toBe(STEPS.length);
});
