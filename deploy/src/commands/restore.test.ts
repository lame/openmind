import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';

const DOOR = 'https://openmind.made-up.workers.dev/api/upkeep';
const OLD = 'bak_00000000010000000000000000';
const RESTORE = `${DOOR}/restore?backup=${OLD}`;
const ROOT = 'r'.repeat(43);

function json(body: unknown, status = 200) {
  return { status, body: JSON.stringify(body) };
}

function kept(can = 'restore') {
  return { backup_id: OLD, made_at: '2026-12-20T08:00:00Z', can };
}

const TABLES = [
  { table: 'people', rows_then: 118, rows_now: 120 },
  { table: 'tags', rows_then: 3, rows_now: 3 },
];
const DONE = { outcome: 'restored', memberships_held: 2, knows_today: true };

function instance(isSetUp = true): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease('1.2.0', { schema_version: 1, readable_from: 1 });
  fake.addInstance('openmind', {
    release: '1.2.0',
    secrets: { ROOT_SECRET: ROOT, SETUP_CODE: 'long-enough-code-for-tests' },
    is_set_up: isSetUp,
  });
  fake.setHttp(`${DOOR}/backups`, json({ items: [kept(), kept('not_open')] }));
  fake.setHttp(RESTORE, json({ backup: kept(), tables: TABLES }));
  fake.setHttp(`${RESTORE}&without_backup=no`, json(DONE));
  fake.setHttp(`${RESTORE}&without_backup=yes`, json(DONE));
  return fake;
}

const said = (fake: FakeCloudflare) => fake.lines.join('\n');
const posts = (fake: FakeCloudflare) =>
  fake.askCalls.filter((call) => call.method === 'POST').map((call) => call.address);

describe('restore', () => {
  it('lists the backups and changes nothing', async () => {
    const fake = instance();
    expect(await run(['restore'], fake)).toBe(0);
    expect(said(fake)).toContain(`${OLD}  made at 2026-12-20T08:00:00Z, can be restored`);
    expect(said(fake)).toContain('does not open with the root secret');
    fake.setHttp(`${DOOR}/backups`, json({ items: [] }));
    expect(await run(['restore'], fake)).toBe(0);
    expect(said(fake)).toContain('There is no backup in the bucket');
    expect(posts(fake)).toEqual([]);
    expect(fake.objects()).toEqual([]);
  });

  it('shows what one would bring back, and changes nothing without --yes', async () => {
    const fake = instance();
    expect(await run(['restore', '--backup', OLD], fake)).toBe(0);
    expect(said(fake)).toContain('people: 120 now, 118 in the backup');
    expect(said(fake)).not.toContain('tags:');
    expect(said(fake)).toContain('Nothing was changed.');
    expect(posts(fake)).toEqual([]);
  });

  it('makes a backup of today first, restores, and says what to look at', async () => {
    const fake = instance();
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(0);
    expect(posts(fake)).toEqual([`${DOOR}/backup`, `${RESTORE}&without_backup=no`]);
    expect(said(fake)).toContain('The backup is in place.');
    expect(said(fake)).toContain('2 memberships wait for a person');
    expect(said(fake)).toContain('npx openmind-host held');
    expect(fake.objects()).toEqual([]);
  });

  it('makes none where there is nothing to lose, or when the person says so', async () => {
    const empty = instance(false);
    // It is not set up until the fake says so, which it never does.
    expect(await run(['restore', '--backup', OLD, '--yes'], empty)).toBe(1);
    expect(posts(empty)).toEqual([`${RESTORE}&without_backup=yes`]);
    expect(said(empty)).toContain('does not answer as it should yet');
    const fake = instance();
    expect(await run(['restore', '--backup', OLD, '--yes', '--without-backup'], fake)).toBe(0);
    expect(posts(fake)).toEqual([`${RESTORE}&without_backup=yes`]);
  });

  it('restores nothing when the backup of today fails', async () => {
    const fake = instance();
    fake.setBackup('openmind', { mode: 'fail' });
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(1);
    expect(posts(fake)).toEqual([`${DOOR}/backup`]);
  });

  it.each([
    ['running', 'Another restore is running, or'],
    ['not_there', 'There is no backup with this id'],
    ['different', 'not everything came back'],
    ['no_fresh_backup', 'in no backup yet'],
    ['something_new', 'The instance refused: something_new'],
    ['other_side_answers', 'The other side of the move answered'],
    ['newest_first', 'restore that one first'],
  ])('says why it was refused: %s', async (why, text) => {
    const fake = instance();
    fake.setHttp(`${RESTORE}&without_backup=no`, json({ outcome: 'refused', why }));
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(1);
    expect(said(fake)).toContain(text);
    expect(said(fake)).toContain('Nothing was changed.');
    expect(fake.objects()).toEqual([]);
  });

  it.each([
    ['not_open', 'does not open'],
    ['needs_newer_release', 'upgrade first'],
    ['not_finished', 'never finished'],
  ])('does not begin with one that cannot be restored: %s', async (can, text) => {
    const fake = instance();
    fake.setHttp(RESTORE, json({ backup: kept(can), tables: [] }));
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(1);
    expect(said(fake)).toContain(text);
    expect(posts(fake)).toEqual([]);
  });

  it('asks for the words before restoring a side whose other side is gone', async () => {
    const fake = instance();
    const gone = `${RESTORE}&without_backup=no&other_side=gone`;
    fake.setHttp(gone, json(DONE));
    fake.type('the other side is gone');
    expect(await run(['restore', '--backup', OLD, '--yes', '--other-side-is-gone'], fake)).toBe(0);
    expect(said(fake)).toContain('type these words: the other side is gone');
    expect(posts(fake)).toEqual([`${DOOR}/backup`, gone]);
    expect(said(fake)).toContain('The backup is in place.');
  });

  it('changes nothing when the words do not match', async () => {
    const fake = instance();
    fake.type('yes');
    expect(await run(['restore', '--backup', OLD, '--yes', '--other-side-is-gone'], fake)).toBe(1);
    expect(said(fake)).toContain('The words did not match. Nothing was changed.');
    expect(posts(fake)).toEqual([]);
    const silent = instance();
    expect(await run(['restore', '--backup', OLD, '--yes', '--other-side-is-gone'], silent)).toBe(
      1,
    );
    expect(said(silent)).toContain('The words did not match');
    expect(posts(silent)).toEqual([]);
  });

  it('says when the other side answers, after the words were typed', async () => {
    const fake = instance();
    const gone = `${RESTORE}&without_backup=no&other_side=gone`;
    fake.setHttp(gone, json({ outcome: 'refused', why: 'other_side_answers' }));
    fake.type('the other side is gone');
    expect(await run(['restore', '--backup', OLD, '--yes', '--other-side-is-gone'], fake)).toBe(1);
    expect(said(fake)).toContain('The other side of the move answered');
    expect(said(fake)).toContain('Nothing was changed.');
    expect(posts(fake)).toEqual([`${DOOR}/backup`, gone]);
  });

  it('never says that nothing changed when it does not know', async () => {
    const fake = instance();
    fake.setHttp(`${RESTORE}&without_backup=no`, null);
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(1);
    expect(said(fake)).toContain('It may have gone through');
  });

  it('says who may hear from the studio again when today could not be read', async () => {
    const fake = instance();
    fake.setHttp(`${RESTORE}&without_backup=no`, json({ ...DONE, knows_today: false }));
    expect(await run(['restore', '--backup', OLD, '--yes'], fake)).toBe(0);
    expect(said(fake)).toContain('may get them again');
    expect(said(fake)).toContain('could be given once more');
    expect(said(fake)).toContain('can sign in or act again');
  });

  it('knows a release from before, and an answer that it cannot read', async () => {
    const fake = instance();
    fake.setHttp(`${DOOR}/backups`, json({ code: 'not_found' }, 404));
    expect(await run(['restore'], fake)).toBe(1);
    expect(said(fake)).toContain('upgrade first');
    for (const body of ['no json', '{"items":[{"backup_id":1}]}', '[]']) {
      const other = instance();
      other.setHttp(`${DOOR}/backups`, { status: 200, body });
      expect(await run(['restore'], other), body).toBe(1);
      expect(said(other), body).toContain('openmind-host@latest');
    }
    fake.setHttp(`${DOOR}/backups`, json({}, 503));
    expect(await run(['restore'], fake)).toBe(1);
    expect(said(fake)).toContain('status 503');
  });
});

describe('held', () => {
  const holding = (messages: unknown[]) => {
    const fake = instance();
    const state = {
      ...{ release: '1.2.0', database: 'ready', fault: null, steps_here: 1, steps_known: 1 },
      ...{ is_set_up: true, has_root_key: true, has_set_up_code: true, has_bucket: true },
      ...{ sends_email: true, backup: null, held: { messages } },
    };
    fake.setHttp(`${DOOR}/state`, json(state));
    fake.setHttp(`${DOOR}/held?then=drop`, json({}));
    fake.setHttp(`${DOOR}/held?then=send`, json({}));
    return fake;
  };

  it('shows what is held, and lets it go in the way that was chosen', async () => {
    const fake = holding([
      { kind: 'SendReceipt', count: 3 },
      { kind: 'SomethingNew', count: 1 },
    ]);
    expect(await run(['held'], fake)).toBe(0);
    expect(said(fake)).toContain('3 held: receipts');
    expect(said(fake)).toContain('1 held: SomethingNew');
    expect(posts(fake)).toEqual([]);
    expect(await run(['held', '--then', 'drop'], fake)).toBe(0);
    expect(await run(['held', '--then', 'send'], fake)).toBe(0);
    expect(posts(fake)).toEqual([`${DOOR}/held?then=drop`, `${DOOR}/held?then=send`]);
  });

  it('says that timed work stands still, also when no message is held', async () => {
    const fake = holding([]);
    expect(await run(['held'], fake)).toBe(0);
    expect(said(fake)).toContain('timed work stand still');
    expect(await run(['doctor'], fake)).toBe(1);
    expect(said(fake)).toContain('wrong: A backup was restored');
  });

  it('has nothing to do otherwise', async () => {
    const fake = instance();
    expect(await run(['held', '--then', 'send'], fake)).toBe(0);
    expect(said(fake)).toContain('Nothing is held.');
    expect(posts(fake)).toEqual([]);
  });
});
