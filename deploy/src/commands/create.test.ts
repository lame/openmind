import { describe, expect, it } from 'vitest';
import { isFields, parseJson } from '../json.ts';
import { run } from '../main.ts';
import { makeRelease, OTHER_SEED, type BuiltRelease } from '../release-fixture.ts';
import { createFakeWorld, type FakeCloudflare, type FakeOptions } from '../testing.ts';

const ROOT = /^[A-Za-z0-9_-]{43}$/u;
const SETUP = /^[abcdefghjkmnpqrstuvwxyz23456789]{4}(?:-[abcdefghjkmnpqrstuvwxyz23456789]{4}){5}$/u;

function fakeFor(release: BuiltRelease, options?: FakeOptions): FakeCloudflare {
  const fake = createFakeWorld(options);
  fake.registerRelease(release.manifest.version, {
    schema_version: release.manifest.schema_version,
    readable_from: release.manifest.schema_version,
  });
  fake.setFile('release.tar.gz', release.archive);
  fake.setFile('trust.txt', release.public_key);
  return fake;
}

function createArgs(extra: readonly string[] = []): readonly string[] {
  return [
    'create',
    '--near',
    'enam',
    '--release',
    'release.tar.gz',
    '--trust',
    'trust.txt',
    ...extra,
  ];
}

function secretSets(fake: FakeCloudflare, key: string): readonly { value: string; at: number }[] {
  const found: { value: string; at: number }[] = [];
  fake.events.forEach((event, at) => {
    if (event.kind !== 'wrangler' || event.args[0] !== 'secret' || event.args[1] !== 'bulk') {
      return;
    }
    const parsed = event.stdin === null ? undefined : parseJson(event.stdin);
    if (!isFields(parsed)) {
      return;
    }
    const value = parsed[key];
    if (typeof value === 'string') {
      found.push({ value, at });
    }
  });
  return found;
}

function everyArg(fake: FakeCloudflare): readonly string[] {
  return fake.wranglerCalls.flatMap((call) => [...call.args]);
}

function shape(fake: FakeCloudflare): unknown {
  const current = fake.current('openmind');
  return {
    buckets: fake.buckets(),
    current: current === null ? null : { release: current.release, hosted: current.hosted },
    secrets: fake.secretNames('openmind'),
    foreign: fake.isForeign('openmind'),
  };
}

/** A visit that was cut off can leave the object of its key, which opens nothing after an hour. */
function assertUpkeepHidden(fake: FakeCloudflare, mayStay: number): void {
  const keys = new Set(fake.askCalls.flatMap((call) => call.key ?? []));
  expect(keys.size).toBeGreaterThan(0);
  const seen = fake.wranglerCalls.flatMap((call) => [...call.args, call.stdin ?? '']);
  for (const key of keys) {
    expect([...fake.lines, ...seen].filter((text) => text.includes(key))).toEqual([]);
  }
  expect(fake.objects().length).toBeLessThanOrEqual(mayStay);
}

function assertRootShownBeforeSet(fake: FakeCloudflare): void {
  const sets = secretSets(fake, 'ROOT_SECRET');
  expect(sets).toHaveLength(1);
  const only = sets[0];
  if (only === undefined) {
    return;
  }
  expect(only.value).toMatch(ROOT);
  const sheet = fake.events.findIndex(
    (event) => event.kind === 'say' && event.line === `Root secret: ${only.value}`,
  );
  expect(sheet).toBeGreaterThanOrEqual(0);
  expect(sheet).toBeLessThan(only.at);
  const mentions = fake.lines.filter((line) => line.includes(only.value));
  expect(mentions).toEqual([`Root secret: ${only.value}`]);
  expect(everyArg(fake).some((arg) => arg.includes(only.value))).toBe(false);
}

function assertSetupPrinted(fake: FakeCloudflare): void {
  const setup = fake.secretValue('openmind', 'SETUP_CODE');
  if (setup === undefined) {
    return;
  }
  expect(setup).toMatch(SETUP);
  const line = `Your set-up code is: ${setup}`;
  expect(fake.lines.filter((entry) => entry.includes(setup))).toEqual([line]);
  expect(everyArg(fake).some((arg) => arg.includes(setup))).toBe(false);
}

function assertHygiene(fake: FakeCloudflare, mayStay = 0): void {
  assertUpkeepHidden(fake, mayStay);
  assertRootShownBeforeSet(fake);
  assertSetupPrinted(fake);
}

describe('create', () => {
  it('creates from nothing, prints the sheet before the secret, and sets a setup code', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    expect(await run(createArgs(), fake)).toBe(0);
    expect(fake.buckets()).toEqual(['openmind-files']);
    const current = fake.current('openmind');
    expect(current?.release).toBe('1.2.3');
    expect(current?.hosted).toEqual({
      address: 'https://openmind.made-up.workers.dev',
      domain: null,
      bucket: 'openmind-files',
      previous: null,
    });
    expect(fake.secretNames('openmind')).toEqual(['ROOT_SECRET', 'SETUP_CODE']);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toMatch(ROOT);
    expect(fake.secretValue('openmind', 'SETUP_CODE')).toMatch(SETUP);
    expect(fake.deployCount()).toBe(2);
    expect(fake.lines).toContain(
      'Finish the set-up at https://openmind.made-up.workers.dev/set-up',
    );
    expect(fake.lines).toContain(`Day: 2026-12-26`);
    assertHygiene(fake);
  });

  it('deploys once and keeps the domain when one is given', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    expect(await run(createArgs(['--domain', 'book.example.com']), fake)).toBe(0);
    expect(fake.deployCount()).toBe(1);
    expect(fake.current('openmind')?.hosted).toEqual({
      address: 'book.example.com',
      domain: 'book.example.com',
      bucket: 'openmind-files',
      previous: null,
    });
    expect(fake.lines).toContain('Finish the set-up at https://book.example.com/set-up');
    assertHygiene(fake);
  });

  it('makes nothing new without a region, and hands the region to the Worker', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    const without = ['create', '--release', 'release.tar.gz', '--trust', 'trust.txt'];
    expect(await run(without, fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('weur  western Europe');
    expect(fake.deployCount()).toBe(0);
    expect(fake.buckets()).toEqual([]);
    expect(await run([...without, '--near', 'mars'], fake)).toBe(2);
    expect(await run([...without, '--near', 'weur'], fake)).toBe(0);
    // Without a domain it deploys twice, and both have to say it.
    expect(fake.regions()).toEqual(['weur', 'weur']);
    // What is there already has its place.
    expect(await run(without, fake)).toBe(0);
    // Later the variable stays what it was, whatever is said then.
    const moved = [...without, '--near', 'enam', '--domain', 'book.example.com'];
    expect(await run(moved, fake)).toBe(0);
    expect(fake.lines.join('\n')).toContain('--near changes nothing');
    expect(fake.regions()).toEqual(['weur', 'weur', null]);
  });

  it('takes a domain that leads elsewhere only when a person says so', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release, { taken: ['book.example.com'] });
    const args = createArgs(['--domain', 'book.example.com']);
    expect(await run(args, fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('leads somewhere already');
    expect(fake.deployCount()).toBe(0);
    expect(fake.buckets()).toEqual([]);
    expect(await run([...args, '--take-address'], fake)).toBe(0);
    // Now it leads here, so nobody is asked again.
    expect(await run(args, fake)).toBe(0);
    // An address of one's own is kept without https, and the doctor has to look at it all the same.
    await run(['doctor', '--trust', 'trust.txt'], fake);
    expect(fake.lines.join('\n')).toContain('ok: Connections to the instance withstand');
    expect(fake.deployCount()).toBe(1);
  });

  it('does not take an address for free when nobody can say so', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release, { hears_no_names: true });
    expect(await run(createArgs(['--domain', 'book.example.com']), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('No name server can be asked');
    expect(fake.deployCount()).toBe(0);
    expect(fake.buckets()).toEqual([]);
  });

  it('takes --take-address only with a domain, and a domain in capitals for the same', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release, { taken: ['book.example.com'] });
    expect(await run(createArgs(['--take-address']), fake)).toBe(2);
    expect(fake.lines.join('\n')).toContain('needs the address after --domain');
    const args = createArgs(['--domain', 'book.example.com', '--take-address']);
    expect(await run(args, fake)).toBe(0);
    expect(await run(createArgs(['--domain', 'Book.Example.com']), fake)).toBe(0);
    expect(fake.deployCount()).toBe(1);
  });

  it('ends in the same state after a cut off at each outside call, and sets the root secret once', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const baseline = fakeFor(release);
    expect(await run(createArgs(), baseline)).toBe(0);
    const before = shape(baseline);
    const total = baseline.externalCalls();
    expect(total).toBeGreaterThan(10);
    for (let cut = 0; cut <= total; cut += 1) {
      const fake = fakeFor(release);
      fake.cutOffAfter(cut);
      const first = await run(createArgs(), fake);
      if (cut < total) {
        expect(first, `cut ${cut}`).toBe(1);
      }
      fake.cutOffAfter(null);
      expect(await run(createArgs(), fake), `again ${cut}`).toBe(0);
      expect(shape(fake), `shape ${cut}`).toEqual(before);
      assertHygiene(fake, 1);
    }
  });

  it('leaves a foreign Worker of that name untouched', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    fake.addForeignWorker('openmind');
    expect(await run(createArgs(), fake)).toBe(1);
    expect(fake.isForeign('openmind')).toBe(true);
    expect(fake.versionIds('openmind')).toHaveLength(1);
    expect(fake.secretNames('openmind')).toEqual([]);
    expect(fake.deployCount()).toBe(0);
    expect(fake.askCalls).toHaveLength(0);
    expect(fake.lines.join('\n')).toContain('not an Openmind');
  });

  it('stops when the instance is set up but has no root secret, and never makes one', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    fake.addInstance('openmind', {
      release: '1.2.3',
      secrets: { SETUP_CODE: 'long-enough-code-for-tests' },
      is_set_up: true,
    });
    expect(await run(createArgs(), fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('only its old root secret opens that data');
    expect(text).toContain('recovery sheet');
    expect(fake.secretNames('openmind')).not.toContain('ROOT_SECRET');
    expect(fake.secretValue('openmind', 'SETUP_CODE')).toBe('long-enough-code-for-tests');
    expect(fake.objects()).toEqual([]);
    expect(fake.deployCount()).toBe(0);
    expect(fake.lines.some((line) => line.includes('Root secret:'))).toBe(false);
  });

  it('makes no root secret beside the backups of an earlier instance, and takes the old one from a file', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    const item = { backup_id: 'bak_1', made_at: '2026-12-20T08:00:00Z', can: 'not_open' };
    const list = { status: 200, body: JSON.stringify({ items: [item] }) };
    fake.setHttp('https://openmind.made-up.workers.dev/api/upkeep/backups', list);
    expect(await run(createArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('holds backups of an earlier Openmind');
    expect(fake.secretNames('openmind')).toEqual([]);

    fake.setFile('root.txt', 'too short');
    expect(await run(createArgs(['--root-secret', 'root.txt']), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('holds no root secret');
    const old = 'o'.repeat(43);
    fake.setFile('root.txt', `${old}\n`);
    expect(await run(createArgs(['--root-secret', 'root.txt']), fake)).toBe(0);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe(old);
    expect(fake.lines.join('\n')).toContain('npx openmind-host restore');
    expect(fake.lines.join('\n')).not.toContain(old);
  });

  it('keeps the root secret of an instance that has data', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    const secrets = { ROOT_SECRET: 'r'.repeat(43), SETUP_CODE: 'long-enough-code-for-tests' };
    fake.addInstance('openmind', { release: '1.2.3', secrets, is_set_up: true });
    fake.setFile('root.txt', 'o'.repeat(43));
    expect(await run(createArgs(['--root-secret', 'root.txt']), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('the one it has was kept');
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe('r'.repeat(43));
  });

  it('says that an instance with another release is left alone and points to upgrade', async () => {
    const installed = makeRelease({ version: '1.0.0', schema_version: 1 });
    const newer = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(newer);
    fake.registerRelease('1.0.0', { schema_version: 1, readable_from: 1 });
    fake.addInstance('openmind', {
      release: '1.0.0',
      secrets: {
        ROOT_SECRET: 'r'.repeat(43),
        SETUP_CODE: 'long-enough-code-for-tests',
      },
      is_set_up: true,
    });
    expect(await run(createArgs(), fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.0.0');
    expect(fake.deployCount()).toBe(0);
    expect(fake.lines.join('\n')).toContain('Run npx openmind-host upgrade');
    expect(fake.lines.join('\n')).toContain('already set up and runs release 1.0.0');
    expect(installed.manifest.version).toBe('1.0.0');
  });

  it('lists every account name and id when more than one account is there, and never prints the email', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release, {
      accounts: [
        { id: 'acct-one', name: 'Harbour Yoga' },
        { id: 'acct-two', name: 'River Studio' },
      ],
    });
    expect(await run(createArgs(), fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('Harbour Yoga: acct-one');
    expect(text).toContain('River Studio: acct-two');
    expect(text).toContain('--account');
    expect(text).not.toContain('owner@example.com');
    expect(fake.buckets()).toEqual([]);
    expect(fake.wranglerCalls).toHaveLength(1);
    expect(await run(createArgs(['--account', 'acct-two']), fake)).toBe(0);
    const calls = fake.wranglerCalls.filter((call) => call.args[0] !== 'whoami');
    expect(calls.length).toBeGreaterThan(0);
    expect(calls.every((call) => call.account === 'acct-two')).toBe(true);
    expect(fake.lines.join('\n')).not.toContain('owner@example.com');
  });

  it('says how to turn R2 on when it is off, and changes nothing', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release, { r2_on: false });
    expect(await run(createArgs(), fake)).toBe(1);
    const text = fake.lines.join('\n');
    expect(text).toContain('R2 is not turned on');
    expect(text).toContain('Cloudflare dashboard');
    expect(text).toContain('run the same command again');
    expect(fake.buckets()).toEqual([]);
    expect(fake.current('openmind')).toBeNull();
    expect(fake.deployCount()).toBe(0);
  });

  it('changes nothing for a package with a wrong signature', async () => {
    const signed = makeRelease({ version: '1.2.3', schema_version: 4, seed: OTHER_SEED });
    const trusted = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = createFakeWorld();
    fake.setFile('release.tar.gz', signed.archive);
    fake.setFile('trust.txt', trusted.public_key);
    expect(await run(createArgs(), fake)).toBe(1);
    expect(fake.lines.join('\n')).toContain('No trusted key signed this package');
    expect(fake.wranglerCalls).toEqual([]);
    expect(fake.buckets()).toEqual([]);
    expect(fake.current('openmind')).toBeNull();
    expect(fake.secretNames('openmind')).toEqual([]);
  });

  it('makes no root secret while the database is refused, because nobody knows what is in it', async () => {
    const fake = fakeFor(makeRelease({ version: '1.2.3', schema_version: 4 }));
    fake.registerRelease('1.2.3', { schema_version: 4, fail_migration: 'step 4 failed' });
    fake.addInstance('openmind', { release: '1.2.3', is_set_up: true });
    expect(await run(createArgs(), fake)).toBe(1);
    expect(fake.secretNames('openmind')).toEqual([]);
    expect(fake.lines.join('\n')).toContain('step 4 failed');
    expect(fake.lines.join('\n')).toContain('go-back');
  });

  it('installs the same release again when the instance does not answer', async () => {
    const fake = fakeFor(makeRelease({ version: '1.2.3', schema_version: 4 }));
    const secrets = { ROOT_SECRET: 'r'.repeat(43), SETUP_CODE: 'long-enough-code-for-tests' };
    fake.addInstance('openmind', { release: '1.2.3', secrets, is_set_up: true });
    fake.loseAddress('openmind');
    expect(await run(createArgs(), fake)).toBe(0);
    expect(fake.deployCount()).toBe(1);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe(secrets.ROOT_SECRET);
    expect(fake.lines.join('\n')).toContain('installed again');
  });

  it('repairs with the release that runs and not with the newest', async () => {
    const running = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(running);
    const releases = 'https://api.github.com/repos/lame/openmind/releases';
    const asset = (version: string) => ({
      name: `openmind-${version}.tar.gz`,
      browser_download_url: `https://github.com/made-up/${version}`,
    });
    for (const [at, version] of [
      ['latest', '1.9.0'],
      ['tags/v1.2.3', '1.2.3'],
    ] as const) {
      const body = JSON.stringify({ tag_name: `v${version}`, assets: [asset(version)] });
      fake.setHttp(`${releases}/${at}`, { status: 200, body });
    }
    fake.setDownload('https://github.com/made-up/1.2.3', running.archive);
    const hosted = { address: '', domain: null, bucket: 'openmind-files', previous: null };
    fake.addInstance('openmind', { release: '1.2.3', hosted });
    expect(await run(['create', '--near', 'enam', '--trust', 'trust.txt'], fake)).toBe(0);
    expect(fake.current('openmind')?.release).toBe('1.2.3');
    expect(fake.current('openmind')?.hosted.address).toBe('https://openmind.made-up.workers.dev');
  });

  it('forgets the release before when the address changes, because that one has the old address', async () => {
    const fake = fakeFor(makeRelease({ version: '1.2.3', schema_version: 4 }));
    fake.addInstance('openmind', {
      release: '1.2.3',
      secrets: { ROOT_SECRET: 'r'.repeat(43) },
      is_set_up: true,
      hosted: {
        address: 'https://openmind.made-up.workers.dev',
        domain: null,
        bucket: 'openmind-files',
        previous: { version_id: 'v0', release: '1.2.0' },
      },
    });
    expect(await run(createArgs(['--domain', 'book.example.com']), fake)).toBe(0);
    expect(fake.current('openmind')?.hosted.previous).toBeNull();
    expect(fake.current('openmind')?.hosted.address).toBe('book.example.com');
    expect(fake.lines.join('\n')).toContain('cannot go back');
  });

  it('keeps already set secrets when finishing what an earlier run left, and renews the setup code', async () => {
    const release = makeRelease({ version: '1.2.3', schema_version: 4 });
    const fake = fakeFor(release);
    const root = 'r'.repeat(43);
    fake.addInstance('openmind', {
      release: '1.2.3',
      secrets: { ROOT_SECRET: root, SETUP_CODE: 'old-setup-code-1234' },
      is_set_up: false,
    });
    expect(await run(createArgs(), fake)).toBe(0);
    expect(fake.secretValue('openmind', 'ROOT_SECRET')).toBe(root);
    expect(fake.secretValue('openmind', 'SETUP_CODE')).not.toBe('old-setup-code-1234');
    expect(fake.lines.some((line) => line.includes(root))).toBe(false);
    expect(fake.deployCount()).toBe(0);
    expect(fake.objects()).toEqual([]);
  });
});
