import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';

function instance(mode: 'ok' | 'fail' | 'swallow', isSetUp = true): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease('1.2.0', { schema_version: 1, readable_from: 1 });
  fake.addInstance('openmind', {
    release: '1.2.0',
    secrets: isSetUp
      ? { ROOT_SECRET: 'r'.repeat(43), SETUP_CODE: 'long-enough-code-for-tests' }
      : {},
    is_set_up: isSetUp,
    backup: { mode, newest_good_at: '2026-12-26T10:00:00.000Z' },
  });
  return fake;
}

function backupPosts(fake: FakeCloudflare): number {
  return fake.askCalls.filter(
    (call) => call.method === 'POST' && call.address.endsWith('/api/upkeep/backup'),
  ).length;
}

describe('backup', () => {
  it('makes a backup and says when it was made and where it lies', async () => {
    const fake = instance('ok');
    expect(await run(['backup'], fake)).toBe(0);
    expect(fake.lines.join('\n')).toContain('A backup was made at ');
    expect(fake.lines.join('\n')).toContain('lies in the openmind-files bucket');
    expect(backupPosts(fake)).toBe(1);
    expect(fake.objects()).toEqual([]);
  });

  it('stops with a plain message when the backup fails', async () => {
    const fake = instance('fail');
    expect(await run(['backup'], fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('The backup failed.');
    expect(fake.objects()).toEqual([]);
  });

  it('says when the instance is not set up', async () => {
    const fake = instance('ok', false);
    expect(await run(['backup'], fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('not set up yet');
    expect(fake.objects()).toEqual([]);
  });

  it('asks again when a running backup swallows the wish', async () => {
    const fake = instance('swallow');
    expect(await run(['backup'], fake)).toBe(0);
    expect(backupPosts(fake)).toBe(2);
    expect(fake.lines.join('\n')).toContain('A backup was made at ');
    expect(fake.objects()).toEqual([]);
  });

  it('stops before asking when the database is refused', async () => {
    const fake = createFakeWorld();
    fake.registerRelease('1.2.0', { schema_version: 1, fail_migration: 'step 1 failed' });
    fake.addInstance('openmind', {
      release: '1.2.0',
      secrets: { ROOT_SECRET: 'r'.repeat(43), SETUP_CODE: 'long-enough-code-for-tests' },
      is_set_up: true,
    });
    expect(await run(['backup'], fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('The database did not open');
    expect(backupPosts(fake)).toBe(0);
    expect(fake.objects()).toEqual([]);
  });

  it('is not put off by a backup or a trial that failed before', async () => {
    const fake = instance('ok');
    fake.setBackup('openmind', { is_failing: true, failed_tries: 3 });
    expect(await run(['backup'], fake)).toBe(0);
    fake.setBackup('openmind', { mode: 'fail', failed_tries: 3 });
    expect(await run(['backup'], fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('The backup failed.');
  });

  it('still says what it did when the key cannot be removed', async () => {
    const fake = instance('ok');
    fake.breakCommand('r2 object delete', 'Too many requests.');
    expect(await run(['backup'], fake)).toBe(0);
    const text = fake.lines.join('\n');
    expect(text).toContain('A backup was made at ');
    expect(text).toContain('stops working by itself');
  });
});
