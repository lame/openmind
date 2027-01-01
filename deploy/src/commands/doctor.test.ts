import { describe, expect, it } from 'vitest';
import { run } from '../main.ts';
import { makeRelease, type BuiltRelease } from '../release-fixture.ts';
import { createFakeWorld, type FakeCloudflare } from '../testing.ts';

const LATEST = 'https://api.github.com/repos/lame/openmind/releases/latest';
const ASSET = 'https://github.com/made-up/openmind.tar.gz';
const DOCTOR = ['doctor', '--trust', 'trust.txt'];

function publish(fake: FakeCloudflare, release: BuiltRelease): void {
  const version = release.manifest.version;
  fake.setFile('trust.txt', release.public_key);
  fake.setHttp(LATEST, {
    status: 200,
    body: JSON.stringify({
      tag_name: `v${version}`,
      assets: [
        {
          name: `openmind-${version}.tar.gz`,
          browser_download_url: ASSET,
        },
      ],
    }),
  });
  fake.setDownload(ASSET, release.archive);
}

function healthy(release: BuiltRelease): FakeCloudflare {
  const fake = createFakeWorld();
  fake.registerRelease(release.manifest.version, {
    schema_version: release.manifest.schema_version,
    readable_from: release.manifest.schema_version,
  });
  fake.addInstance('openmind', {
    release: release.manifest.version,
    secrets: {
      ROOT_SECRET: 'r'.repeat(43),
      SETUP_CODE: 'long-enough-code-for-tests',
    },
    is_set_up: true,
    sends_email: true,
    backup: { mode: 'ok', newest_good_at: '2026-12-26T10:00:00.000Z' },
  });
  publish(fake, release);
  return fake;
}

const BASE = makeRelease({ version: '1.2.0', schema_version: 4 });

describe('doctor', () => {
  it('says ok for every check on a healthy instance and changes only the short-lived key', async () => {
    const fake = healthy(BASE);
    expect(await run(DOCTOR, fake)).toBe(0);
    expect(fake.lines).toHaveLength(11);
    expect(fake.lines.every((line) => line.startsWith('ok: '))).toBe(true);
    const text = fake.lines.join('\n');
    expect(text).toContain('You are signed in to Cloudflare.');
    expect(text).toContain('ROOT_SECRET and SETUP_CODE');
    expect(text).toContain('openmind-files');
    expect(text).toContain('The database is ready.');
    expect(text).toContain('The instance is set up.');
    expect(text).toContain('An address to send from is set.');
    expect(text).toContain('less than 36 hours ago');
    expect(text).toContain('newest release, 1.2.0');
    expect(fake.deployCount()).toBe(0);
    expect(fake.objects()).toEqual([]);
  });

  it('marks an old backup wrong and gives exit code 1', async () => {
    const fake = healthy(BASE);
    fake.setBackup('openmind', { newest_good_at: '2026-12-24T00:00:00.000Z' });
    expect(await run(DOCTOR, fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('wrong: ');
    expect(text).toContain('older than 36 hours');
  });

  it.each([
    ['nobody', 0, 'ok: The bucket openmind-files is there, and it has no public address.'],
    ['closed domain', 0, 'ok: The bucket openmind-files is there, and it has no'],
    ['shared', 1, 'wrong: The bucket openmind-files has a public address'],
    ['domain', 1, 'wrong: The bucket openmind-files has a public address'],
    ['broken', 0, 'look: The bucket openmind-files is there. Whether it has a public address'],
  ] as const)('says who reaches the bucket: %s', async (reach, code, words) => {
    const fake = healthy(BASE);
    fake.setReach(reach);
    expect(await run(DOCTOR, fake)).toBe(code);
    expect(fake.lines.join('\n')).toContain(words);
  });

  it.each([
    ['post-quantum', 0, 'ok: Connections to the instance withstand quantum computers'],
    ['older', 1, 'wrong: The instance only takes connections that a quantum computer could open'],
    ['unknown', 0, 'look: Whether connections to the instance withstand quantum computers could'],
  ] as const)('says how connections agree on a key: %s', async (seen, code, words) => {
    const fake = healthy(BASE);
    fake.setKeyExchange(seen);
    expect(await run(DOCTOR, fake)).toBe(code);
    expect(fake.lines.join('\n')).toContain(words);
  });

  it('does nothing on a computer that knows only the older connections', async () => {
    const fake = healthy(BASE);
    fake.forgetHybrid();
    expect(await run(DOCTOR, fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('Install the newest Node.js');
    expect(fake.externalCalls()).toBe(0);
    expect(await run(['--help'], fake)).toBe(0);
  });

  it('marks a failing backup wrong', async () => {
    const fake = healthy(BASE);
    fake.setBackup('openmind', { is_failing: true });
    expect(await run(DOCTOR, fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('wrong: The last backup, or the trial of one, failed.');
  });

  it('marks a refused database wrong and shows its fault', async () => {
    const fake = createFakeWorld();
    fake.registerRelease('1.2.0', {
      schema_version: 4,
      fail_migration: 'step 4 failed: a made-up fault',
    });
    fake.addInstance('openmind', {
      release: '1.2.0',
      secrets: {
        ROOT_SECRET: 'r'.repeat(43),
        SETUP_CODE: 'long-enough-code-for-tests',
      },
      is_set_up: true,
      sends_email: true,
    });
    publish(fake, BASE);
    expect(await run(DOCTOR, fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('wrong: The database was refused: step 4 failed: a made-up fault');
    expect(fake.objects()).toEqual([]);
  });

  it('looks at a missing address to send from without failing', async () => {
    const fake = healthy(BASE);
    const current = fake.current('openmind');
    if (current === null) {
      throw new Error('The test instance is missing.');
    }
    const worker = createFakeWorld();
    worker.registerRelease('1.2.0', { schema_version: 4, readable_from: 4 });
    worker.addInstance('openmind', {
      release: '1.2.0',
      secrets: {
        ROOT_SECRET: 'r'.repeat(43),
        SETUP_CODE: 'long-enough-code-for-tests',
      },
      is_set_up: true,
      sends_email: false,
      backup: { mode: 'ok', newest_good_at: '2026-12-26T10:00:00.000Z' },
    });
    publish(worker, BASE);
    expect(await run(DOCTOR, worker)).toBe(0);
    const text = worker.lines.join('\n');
    expect(text).toContain('look: No address to send from is set');
    expect(text).toContain('EMAIL_FROM');
    expect(fake.current('openmind')?.release).toBe(current.release);
  });

  it('looks when GitHub does not answer and when a newer security release is out', async () => {
    const silent = healthy(BASE);
    silent.setHttp(LATEST, null);
    expect(await run(DOCTOR, silent)).toBe(0);
    expect(silent.lines.join('\n')).toContain('look: Could not ask GitHub');

    const newer = makeRelease({
      version: '1.3.0',
      schema_version: 4,
      is_security: true,
    });
    const fake = healthy(BASE);
    publish(fake, newer);
    expect(await run(DOCTOR, fake)).toBe(0);
    const text = fake.lines.join('\n');
    expect(text).toContain('look: A newer release, 1.3.0, is out.');
    expect(text).toContain('security release');
    expect(text).toContain('npx openmind-host upgrade');
  });

  it('lists both accounts when more than one is there, and does not print the email', async () => {
    const fake = healthy(BASE);
    const many = createFakeWorld({
      accounts: [
        { id: 'acct-one', name: 'Harbour Yoga' },
        { id: 'acct-two', name: 'River Studio' },
      ],
    });
    many.setFile('trust.txt', BASE.public_key);
    expect(await run(DOCTOR, many)).toBe(1);
    const text = many.lines.join('\n');
    expect(text).toContain('Harbour Yoga: acct-one');
    expect(text).toContain('River Studio: acct-two');
    expect(text).not.toContain('owner@example.com');
    expect(fake.lines.length).toBe(0);
  });
});
