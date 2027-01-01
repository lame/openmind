import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { GOOD_SEED, makeRelease, OTHER_SEED, type BuiltRelease } from '../release-fixture.ts';
import {
  createFakeWorld,
  type FakeCloudflare,
  type FakeEvent,
  type ReleaseInfo,
} from '../testing.ts';

function upgradeArgs(extra: readonly string[] = []): readonly string[] {
  return ['upgrade', '--release', 'release.tar.gz', '--trust', 'trust.txt', ...extra];
}

function backedUp(fake: FakeCloudflare): boolean {
  return fake.askCalls.some(
    (call) => call.method === 'POST' && call.address.endsWith('/api/upkeep/backup'),
  );
}

function eventAt(fake: FakeCloudflare, match: (event: FakeEvent) => boolean): number {
  return fake.events.findIndex(match);
}

function setup(
  oldRelease: BuiltRelease,
  newRelease: BuiltRelease,
  info: ReleaseInfo = { schema_version: 2, readable_from: 2 },
  backupMode: 'ok' | 'fail' | 'swallow' = 'ok',
): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease(oldRelease.manifest.version, {
    schema_version: oldRelease.manifest.schema_version,
    readable_from: oldRelease.manifest.schema_version,
  });
  fake.registerRelease(newRelease.manifest.version, info);
  fake.addInstance('openmind', {
    release: oldRelease.manifest.version,
    secrets: {
      ROOT_SECRET: 'r'.repeat(43),
      SETUP_CODE: 'long-enough-code-for-tests',
    },
    is_set_up: true,
    backup: { mode: backupMode, newest_good_at: '2026-12-26T10:00:00.000Z' },
  });
  fake.setFile('release.tar.gz', newRelease.archive);
  fake.setFile('trust.txt', newRelease.public_key);
  return fake;
}

const OLD = makeRelease({ version: '1.2.0', schema_version: 1 });
const NEW = makeRelease({ version: '1.3.0', schema_version: 2, upgrades_from: '1.0.0' });

describe('upgrade', () => {
  it('installs a newer release after a backup and records previous', async () => {
    const fake = setup(OLD, NEW);
    const oldId = fake.versionIds('openmind')[0];
    expect(await run(upgradeArgs(), fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
    expect(fake.current('openmind')?.hosted.previous).toEqual({
      version_id: oldId,
      release: '1.2.0',
    });
    expect(fake.current('openmind')?.hosted.address).toBe('https://openmind.made-up.workers.dev');
    expect(fake.deployCount()).toBe(1);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe('r'.repeat(43));
    expect(fake.objects()).toEqual([]);
    expect(backedUp(fake)).toBe(true);
    const backupAt = eventAt(
      fake,
      (event) => event.kind === 'ask' && event.address.endsWith('/api/upkeep/backup'),
    );
    const deployAt = eventAt(
      fake,
      (event) => event.kind === 'wrangler' && event.args[0] === 'deploy',
    );
    expect(backupAt).toBeGreaterThanOrEqual(0);
    expect(backupAt).toBeLessThan(deployAt);
    expect(fake.lines.join('\n')).toContain('The instance is now running release 1.3.0.');
    expect(fake.secretValue('openmind', 'SETUP_CODE')).toBe('long-enough-code-for-tests');
  });

  it('tells where the data was before the release changed it, as long as that is of use', async () => {
    const fake = setup(OLD, NEW);
    expect(await run(upgradeArgs(), fake)).toBe(0);
    const words = 'bookmark before-step-2';
    expect(fake.lines.at(-1)).toContain(words);
    const doctor = ['doctor', '--trust', 'trust.txt'];
    fake.lines.length = 0;
    await run(doctor, fake);
    expect(fake.lines.join('\n')).toContain(words);
    await fake.wait(31 * 24 * 60 * 60 * 1000);
    fake.lines.length = 0;
    await run(doctor, fake);
    expect(fake.lines.join('\n')).not.toContain(words);
  });

  it('says nothing of it when the release has the same database', async () => {
    const same = makeRelease({ version: '1.3.0', schema_version: 1, upgrades_from: '1.0.0' });
    const fake = setup(OLD, same, { schema_version: 1, readable_from: 1 });
    expect(await run(upgradeArgs(), fake)).toBe(0);
    expect(fake.lines.join('\n')).not.toContain('bookmark');
  });

  it('stops before deploying when the backup fails', async () => {
    const fake = setup(OLD, NEW, { schema_version: 2, readable_from: 2 }, 'fail');
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.deployCount()).toBe(0);
    expect(fake.versionIds('openmind')).toHaveLength(1);
    expect(fake.lines.join('\n')).toContain('The backup failed.');
    expect(fake.objects()).toEqual([]);
  });

  it('goes back when the database refuses the new release', async () => {
    const fake = setup(OLD, NEW, {
      schema_version: 2,
      readable_from: 2,
      fail_migration: 'step 2 failed: a made-up fault',
    });
    const oldId = fake.versionIds('openmind')[0];
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.current('openmind')?.version_id).toBe(oldId);
    expect(fake.versionIds('openmind')[1]).not.toBe(oldId);
    const rollbackAt = eventAt(
      fake,
      (event) => event.kind === 'wrangler' && event.args[0] === 'rollback',
    );
    expect(rollbackAt).toBeGreaterThanOrEqual(0);
    expect(fake.deployCount()).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('step 2 failed: a made-up fault');
    expect(text).toContain('Release 1.2.0 is running again.');
    expect(fake.objects()).toEqual([]);
  });

  it('goes back when the new release never answers', async () => {
    const fake = setup(OLD, NEW);
    fake.silenceRelease('1.3.0');
    const oldId = fake.versionIds('openmind')[0];
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.current('openmind')?.version_id).toBe(oldId);
    expect(fake.deployCount()).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('Release 1.3.0 did not answer within 5 minutes.');
    expect(text).toContain('Release 1.2.0 is running again.');
    expect(fake.objects()).toEqual([]);
  });

  it('refuses the same release and points to go-back', async () => {
    const same = makeRelease({ version: '1.2.0', schema_version: 1 });
    const fake = setup(OLD, same);
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('Release 1.2.0 is already running.');
    expect(fake.lines.join('\n')).toContain('go-back');
    expect(backedUp(fake)).toBe(false);
    expect(fake.deployCount()).toBe(0);
  });

  it('refuses an older release and points to go-back', async () => {
    const current = makeRelease({ version: '1.3.0', schema_version: 2 });
    const older = makeRelease({ version: '1.2.0', schema_version: 1 });
    const fake = setup(current, older);
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('Release 1.2.0 is older than release 1.3.0');
    expect(fake.lines.join('\n')).toContain('go-back');
    expect(backedUp(fake)).toBe(false);
    expect(fake.deployCount()).toBe(0);
  });

  it('refuses a release too far from the running one and names the one to install first', async () => {
    const old = makeRelease({ version: '1.0.0', schema_version: 1 });
    const far = makeRelease({ version: '1.3.0', schema_version: 2, upgrades_from: '1.2.0' });
    const fake = setup(old, far);
    expect(await run(upgradeArgs(), fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('can only be installed from release 1.2.0 or newer');
    expect(text).toContain('Install release 1.2.0 first');
    expect(backedUp(fake)).toBe(false);
    expect(fake.deployCount()).toBe(0);
  });

  it('goes on without a backup when asked, and says what that means', async () => {
    const fake = setup(OLD, NEW, { schema_version: 2, readable_from: 2 }, 'fail');
    expect(await run(upgradeArgs(['--without-backup']), fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
    const text = fake.lines.join('\n');
    expect(text).toContain('No backup will be made before this change.');
    expect(text).toContain('may be lost');
    expect(backedUp(fake)).toBe(false);
  });

  it('changes nothing for a package with a wrong signature', async () => {
    const untrusted = makeRelease({
      version: '1.3.0',
      schema_version: 2,
      upgrades_from: '1.0.0',
      seed: OTHER_SEED,
    });
    const fake = setup(OLD, NEW);
    fake.setFile('release.tar.gz', untrusted.archive);
    fake.setFile('trust.txt', NEW.public_key);
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('No trusted key signed this package');
    expect(fake.current('openmind')?.release).toBe('1.2.0');
    expect(fake.wranglerCalls).toEqual([]);
    expect(backedUp(fake)).toBe(false);
  });

  it('refuses to upgrade when the database is not ready', async () => {
    const fake = createFakeWorld();
    fake.registerRelease('1.2.0', { schema_version: 1, fail_migration: 'step 1 failed' });
    fake.registerRelease('1.3.0', { schema_version: 2, readable_from: 2 });
    fake.addInstance('openmind', {
      release: '1.2.0',
      secrets: { ROOT_SECRET: 'r'.repeat(43) },
      is_set_up: true,
    });
    fake.setFile('release.tar.gz', NEW.archive);
    fake.setFile('trust.txt', NEW.public_key);
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('The database did not open');
    expect(fake.lines.join('\n')).toContain('step 1 failed');
    expect(backedUp(fake)).toBe(false);
    expect(fake.deployCount()).toBe(0);
  });

  it('repairs an instance whose database is refused, once the person goes on without a backup', async () => {
    const fake = setup(OLD, NEW, { schema_version: 2, readable_from: 2 });
    fake.registerRelease('1.2.0', { schema_version: 1, fail_migration: 'step 1 failed' });
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('--without-backup');
    expect(await run(upgradeArgs(['--without-backup']), fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
  });

  it('takes a deploy that ended half done back', async () => {
    const fake = setup(OLD, NEW);
    const oldId = fake.versionIds('openmind')[0];
    fake.breakAfterDeploy('The route could not be made.');
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.current('openmind')?.version_id).toBe(oldId);
    const text = fake.lines.join('\n');
    expect(text).toContain('The route could not be made.');
    expect(text).toContain('Release 1.2.0 is running again.');
  });

  it('says that nothing changed when the deploy never began', async () => {
    const fake = setup(OLD, NEW);
    fake.breakCommand('deploy --config', 'Too many requests.');
    expect(await run(upgradeArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('Release 1.2.0 still runs, as before.');
    expect(fake.wranglerCalls.some((call) => call.args[0] === 'rollback')).toBe(false);
  });

  it('upgrades to a release signed with another key, giving only the new key', async () => {
    const first = makeRelease({ version: '1.2.0', schema_version: 1, seed: GOOD_SEED });
    const next = makeRelease({
      version: '1.3.0',
      schema_version: 2,
      upgrades_from: '1.0.0',
      seed: OTHER_SEED,
    });
    expect(next.public_key).not.toBe(first.public_key);
    const fake = setup(first, next);
    expect(await run(upgradeArgs(), fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.3.0');
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe('r'.repeat(43));
  });

  it('says beforehand when there is no way back, and does not offer one after', async () => {
    const far = makeRelease({
      version: '1.3.0',
      schema_version: 2,
      upgrades_from: '1.0.0',
      migration_tag: 'v2',
    });
    const fake = setup(OLD, far);
    expect(await run(upgradeArgs(), fake)).toBe(0);
    expect(fake.lines[0]).toContain('you cannot go back to release 1.2.0');
    expect(fake.current('openmind')?.hosted.previous).toBeNull();
    const broken = setup(OLD, far);
    broken.silenceRelease('1.3.0');
    expect(await run(upgradeArgs(), broken)).toBe(1);
    expect(broken.wranglerCalls.some((call) => call.args[0] === 'rollback')).toBe(false);
    expect(broken.lines.join('\n')).toContain('Your data is kept.');
  });
});
