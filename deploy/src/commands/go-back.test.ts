import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { makeRelease } from '../release-fixture.ts';
import { createFakeWorld, type FakeCloudflare, type FakeEvent } from '../testing.ts';

const OLD = makeRelease({ version: '1.2.0', schema_version: 1 });
const NEW = makeRelease({ version: '1.3.0', schema_version: 2, upgrades_from: '1.0.0' });

const UPGRADE = ['upgrade', '--release', 'release.tar.gz', '--trust', 'trust.txt'];
const GO_BACK = ['go-back'];

interface Running {
  readonly fake: FakeCloudflare;
  readonly oldId: string;
  readonly newId: string;
}

function rollbackEvents(fake: FakeCloudflare): readonly FakeEvent[] {
  return fake.events.filter((event) => event.kind === 'wrangler' && event.args[0] === 'rollback');
}

async function upgraded(readableFrom: number): Promise<Running> {
  const fake = createFakeWorld();
  fake.registerRelease(OLD.manifest.version, { schema_version: 1, readable_from: 1 });
  fake.registerRelease(NEW.manifest.version, {
    schema_version: 2,
    readable_from: readableFrom,
  });
  const oldId = fake.addInstance('openmind', {
    release: OLD.manifest.version,
    secrets: {
      ROOT_SECRET: 'r'.repeat(43),
      SETUP_CODE: 'long-enough-code-for-tests',
    },
    is_set_up: true,
    backup: { mode: 'ok', newest_good_at: '2026-12-26T10:00:00.000Z' },
  });
  fake.setFile('release.tar.gz', NEW.archive);
  fake.setFile('trust.txt', NEW.public_key);
  expect(await run(UPGRADE, fake)).toBe(0);
  const newId = fake.current('openmind')?.version_id;
  if (newId === undefined) {
    throw new Error('The upgrade did not leave a version.');
  }
  return { fake, oldId, newId };
}

describe('go-back', () => {
  it('goes back to the previous release when the older release can read the database', async () => {
    const { fake, oldId } = await upgraded(1);
    expect(await run(GO_BACK, fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.current('openmind')?.version_id).toBe(oldId);
    expect(fake.current('openmind')?.hosted.previous).toBeNull();
    expect(fake.lines.join('\n')).toContain('The instance is now running release 1.2.0.');
    expect(fake.objects()).toEqual([]);
  });

  it('rolls forward and says it cannot go back past this point when the database is refused', async () => {
    const { fake, newId } = await upgraded(2);
    expect(await run(GO_BACK, fake)).toBe(1);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
    expect(fake.current('openmind')?.version_id).toBe(newId);
    expect(rollbackEvents(fake)).toHaveLength(2);
    const text = fake.lines.join('\n');
    expect(text).toContain('could not open the database');
    expect(text).toContain('cannot go back past this point');
    expect(text).toContain('Release 1.3.0 is running again.');
    expect(fake.objects()).toEqual([]);
  });

  it('says so and does nothing when there is no previous release', async () => {
    const fake = createFakeWorld();
    fake.registerRelease('1.2.0', { schema_version: 1, readable_from: 1 });
    fake.addInstance('openmind', {
      release: '1.2.0',
      secrets: { ROOT_SECRET: 'r'.repeat(43), SETUP_CODE: 'long-enough-code-for-tests' },
      is_set_up: true,
    });
    expect(await run(GO_BACK, fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('no earlier release to go back to');
    expect(rollbackEvents(fake)).toHaveLength(0);
    expect(fake.askCalls).toHaveLength(0);
  });

  it('stops before rolling back when the backup fails', async () => {
    const { fake, newId } = await upgraded(1);
    const before = rollbackEvents(fake).length;
    fake.setBackup('openmind', {
      mode: 'fail',
      newest_good_at: '2026-12-26T10:00:00.000Z',
    });
    expect(await run(GO_BACK, fake)).toBe(1);
    expect(fake.current('openmind')?.version_id).toBe(newId);
    expect(rollbackEvents(fake)).toHaveLength(before);
    expect(fake.lines.join('\n')).toContain('The backup failed.');
    expect(fake.objects()).toEqual([]);
  });

  it('goes on without a backup when asked on go-back too', async () => {
    const { fake } = await upgraded(1);
    fake.setBackup('openmind', {
      mode: 'fail',
      newest_good_at: '2026-12-26T10:00:00.000Z',
    });
    expect(await run(['go-back', '--without-backup'], fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.lines.join('\n')).toContain('No backup will be made before this change.');
  });

  it('leaves an instance that can still be looked after, and upgraded again', async () => {
    const { fake } = await upgraded(1);
    expect(await run(GO_BACK, fake)).toBe(0);
    expect(await run(['backup'], fake)).toBe(0);
    expect(await run(UPGRADE, fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
    expect(await run(GO_BACK, fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
  });

  it('goes back without a backup when the database does not open', async () => {
    const { fake } = await upgraded(1);
    fake.registerRelease('1.3.0', { schema_version: 2, fail_migration: 'step 2 failed' });
    expect(await run(GO_BACK, fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.lines.join('\n')).toContain('no backup is needed');
  });

  it('asks before it goes back from a release that does not answer', async () => {
    const { fake, newId } = await upgraded(1);
    fake.silenceRelease('1.3.0');
    expect(await run(GO_BACK, fake)).toBe(1);
    expect(fake.current('openmind')?.version_id).toBe(newId);
    expect(fake.lines.join('\n')).toContain('--without-backup');
    expect(await run([...GO_BACK, '--without-backup'], fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
  });

  it('says that nothing changed when Cloudflare does not put the version back', async () => {
    const { fake, newId } = await upgraded(1);
    fake.breakCommand('rollback', 'The version was deleted.');
    expect(await run(GO_BACK, fake)).toBe(1);
    expect(fake.current('openmind')?.version_id).toBe(newId);
    expect(fake.lines.join('\n')).toContain('Release 1.3.0 still runs');
  });
});
