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
  return ['create', '--release', 'release.tar.gz', '--trust', 'trust.txt', ...extra];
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

function assertUpkeepHidden(fake: FakeCloudflare): void {
  const upkeep = secretSets(fake, 'UPKEEP_KEY').map((set) => set.value);
  expect(upkeep.length).toBeGreaterThan(0);
  for (const key of upkeep) {
    expect(fake.lines.some((line) => line.includes(key))).toBe(false);
    expect(everyArg(fake).some((arg) => arg.includes(key))).toBe(false);
  }
  expect(fake.secretNames('openmind')).not.toContain('UPKEEP_KEY');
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

function assertHygiene(fake: FakeCloudflare): void {
  assertUpkeepHidden(fake);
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
      assertHygiene(fake);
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
    expect(fake.secretNames('openmind')).not.toContain('UPKEEP_KEY');
    expect(fake.deployCount()).toBe(0);
    expect(fake.lines.some((line) => line.includes('Root secret:'))).toBe(false);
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
    expect(fake.lines.join('\n')).toContain('already running here');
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
    expect(fake.secretNames('openmind')).not.toContain('UPKEEP_KEY');
  });
});
