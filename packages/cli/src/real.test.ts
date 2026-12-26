import { execFileSync } from 'node:child_process';
import { get } from 'node:http';
import { connect } from 'node:net';
import { mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, expect, it } from 'vitest';
import { withProxy } from './proxy.ts';
import { real } from './real.ts';

const folder = mkdtempSync(join(tmpdir(), 'openmind-'));
afterAll(() => {
  rmSync(folder, { recursive: true });
});

const status = (address: string) =>
  new Promise<number | undefined>((resolve, reject) => {
    get(address, (response) => {
      response.resume();
      resolve(response.statusCode);
    }).on('error', reject);
  });

it('waits for its own browser, and lets go of a connection that was never used', async () => {
  const listening = await real.listen('ours', 10_000);
  expect(await status(`${listening.address}?state=another&code=1`)).toBe(404);
  const spare = connect(Number(new URL(listening.address).port), '127.0.0.1');
  const isClosed = new Promise((resolve) =>
    spare.on('close', resolve).on('error', () => undefined),
  );
  await new Promise((resolve) => spare.on('connect', resolve));
  expect(await status(`${listening.address}?state=ours&code=2`)).toBe(200);
  expect((await listening.answer)?.get('code')).toBe('2');
  listening.close();
  await isClosed;
});

it('stops waiting for a browser that does not come', async () => {
  const listening = await real.listen('ours', 1);
  expect(await listening.answer).toBeNull();
  listening.close();
});

it('keeps a file for this person alone, and leaves no draft behind', () => {
  const path = join(folder, 'deep', 'one.json');
  real.keep(path, 'a');
  real.keep(path, 'b');
  expect([real.read(path), readdirSync(join(folder, 'deep'))]).toEqual(['b', ['one.json']]);
  expect(statSync(path).mode & 0o077).toBe(0);
  // A folder stands where the file should go.
  expect(() => {
    real.keep(join(folder, 'deep'), 'c');
  }).toThrow();
  expect(real.list(folder)).toEqual(['deep']);
  real.keep(path, null);
  expect([real.read(path), real.list(join(folder, 'none'))]).toEqual([null, []]);
});

it('says why an address does not answer', async () => {
  await expect(real.ask('http://127.0.0.1:1/', { method: 'GET' })).rejects.toThrow(
    /ECONNREFUSED|bad port/,
  );
});

it('tells Node to use the proxy of the machine, but never for this computer', () => {
  expect(withProxy({})).toBeNull();
  expect(withProxy({ HTTPS_PROXY: 'http://proxy.example', NODE_USE_ENV_PROXY: '0' })).toBeNull();
  expect(withProxy({ https_proxy: 'http://proxy.example', no_proxy: 'a.example' })).toMatchObject({
    NODE_USE_ENV_PROXY: '1',
    NO_PROXY: 'a.example,localhost,127.0.0.1,[::1]',
  });
});

it('runs as the one file that is installed, also behind a proxy', () => {
  execFileSync('npm', ['run', '-s', 'build:cli'], { stdio: 'ignore' });
  const run = (env: Record<string, string>) =>
    execFileSync(process.execPath, ['packages/cli/dist/openmind.js', '--version'], {
      encoding: 'utf8',
      env,
    });
  expect(run({})).toMatch(/^\d+\.\d+\.\d+\n$/);
  expect(run({ HTTPS_PROXY: 'http://127.0.0.1:1' })).toBe(run({}));
}, 30_000);
