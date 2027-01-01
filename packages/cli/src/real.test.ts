import { execFileSync, spawn } from 'node:child_process';
import { createServer, get } from 'node:http';
import { connect } from 'node:net';
import { mkdtempSync, readdirSync, rmSync, statSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { text } from 'node:stream/consumers';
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
  const odd = connect(Number(new URL(listening.address).port), '127.0.0.1');
  odd.write('GET // HTTP/1.1\r\nHost: here\r\n\r\n');
  expect(await text(odd)).toContain('404');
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

it('can make connections that withstand a quantum computer', () => {
  expect(real.knowsHybrid()).toBe(true);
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
    no_proxy: 'a.example,localhost,127.0.0.1,[::1]',
  });
  expect(withProxy({ HTTPS_PROXY: 'proxy.example:80' })).toMatchObject({
    HTTPS_PROXY: 'http://proxy.example:80',
  });
  expect(withProxy({ HTTPS_PROXY: 'socks5://proxy.example' })).toBeNull();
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

it('stops when it is stopped, also behind a proxy, and never asks the proxy for this computer', async () => {
  let asked = 0;
  let begins: () => void = () => undefined;
  const hasBegun = new Promise<void>((resolve) => {
    begins = resolve;
  });
  // Stands for the instance and for the proxy at once: only a proxy is asked for CONNECT.
  const server = createServer(() => {
    begins();
  }).on('connect', (_, socket) => {
    asked += 1;
    socket.destroy();
    begins();
  });
  await new Promise<void>((resolve) => server.listen(0, '127.0.0.1', resolve));
  const bound = server.address();
  const here = `127.0.0.1:${typeof bound === 'object' && bound !== null ? bound.port : 0}`;
  const env = {
    OPENMIND_CONFIG_DIR: folder,
    OPENMIND_ADDRESS: `http://${here}`,
    OPENMIND_KEY: 'omk.made-up',
    HTTP_PROXY: here,
    no_proxy: 'a.example',
  };
  const started = spawn(process.execPath, ['packages/cli/src/main.ts', 'actions'], { env });
  // Both programs hold this, so it ends only when both have ended.
  const isOver = text(started.stdout);
  await hasBegun;
  started.kill('SIGTERM');
  await isOver;
  const exit = started.exitCode ?? (await new Promise((resolve) => started.on('exit', resolve)));
  expect([exit, asked]).toEqual([143, 0]);
  server.closeAllConnections();
  server.close();
}, 30_000);
