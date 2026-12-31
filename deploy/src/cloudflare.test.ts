import { describe, expect, it } from 'vitest';
import { currentWorker, ensureBucket, resolveAccount, type WorkerRef } from './cloudflare.ts';
import { createFakeWorld } from './testing.ts';

const REF: WorkerRef = { name: 'openmind', account: 'acct-one' };

describe('cloudflare', () => {
  it('signs in through Wrangler once when whoami says not signed in', async () => {
    const fake = createFakeWorld({ signed_in: false, login_succeeds: true });
    expect(await resolveAccount(fake, undefined)).toBe('acct-one');
    const logins = fake.wranglerCalls.filter((call) => call.args[0] === 'login');
    expect(logins).toHaveLength(1);
    expect(logins[0]?.is_talk).toBe(true);
    const whoamis = fake.wranglerCalls.filter((call) => call.args[0] === 'whoami');
    expect(whoamis).toHaveLength(2);
  });

  it('stops when sign-in does not finish', async () => {
    const fake = createFakeWorld({ signed_in: false, login_succeeds: false });
    await expect(resolveAccount(fake, undefined)).rejects.toThrow('Signing in to Cloudflare');
  });

  it('stops when more than one version is live', async () => {
    const fake = createFakeWorld();
    fake.addInstance('openmind', { release: '1.2.0' });
    const id = fake.current('openmind')?.version_id ?? '';
    fake.setLiveVersions('openmind', [
      { version_id: id, percentage: 50 },
      { version_id: 'other', percentage: 50 },
    ]);
    await expect(currentWorker(fake, REF)).rejects.toThrow('More than one version');
  });

  it('makes the bucket only when it is missing', async () => {
    const fake = createFakeWorld();
    expect(await ensureBucket(fake, REF, 'openmind-files')).toBe(true);
    expect(await ensureBucket(fake, REF, 'openmind-files')).toBe(false);
    expect(fake.wranglerCalls.filter((call) => call.args[2] === 'create')).toHaveLength(1);
  });
});
