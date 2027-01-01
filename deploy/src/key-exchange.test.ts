import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { createServer as createPlain, type Server } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createServer, type TlsOptions } from 'node:tls';
import { afterAll, describe, expect, it } from 'vitest';
import { keyExchangeOf, knowsHybrid } from './key-exchange.ts';

const folder = mkdtempSync(join(tmpdir(), 'openmind-tls-'));
afterAll(() => {
  rmSync(folder, { recursive: true });
});
const key = join(folder, 'key.pem');
const cert = join(folder, 'cert.pem');
execFileSync(
  'openssl',
  [
    ...['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=localhost'],
    ...['-addext', 'subjectAltName=DNS:localhost', '-keyout', key, '-out', cert],
  ],
  { stdio: 'ignore' },
);
const ca = readFileSync(cert);

async function seen(server: Server, trusted = true) {
  await new Promise<void>((resolve) => {
    server.listen(0, 'localhost', resolve);
  });
  const bound = server.address();
  const port = typeof bound === 'object' && bound !== null ? bound.port : 0;
  const found = await keyExchangeOf(`https://localhost:${port}`, trusted ? { ca } : {});
  server.close();
  return found;
}

const secure = (more: TlsOptions) =>
  createServer({ key: readFileSync(key), cert: ca, ...more }, (socket) => {
    socket.on('error', () => undefined).end();
  });

describe('the exchange of keys', () => {
  it('is seen for what it is', async () => {
    expect(await seen(secure({}))).toBe('post-quantum');
    expect(await seen(secure({ ecdhCurve: 'X25519' }))).toBe('older');
    expect(await seen(secure({ maxVersion: 'TLSv1.2' }))).toBe('older');
  });

  it('is unknown where nobody proves who answers', async () => {
    expect(await seen(secure({}), false)).toBe('unknown');
    // As a new address, before its certificate is there.
    expect(await seen(createServer({}, (socket) => socket.end()))).toBe('unknown');
    expect(await seen(createPlain((socket) => socket.destroy()))).toBe('unknown');
    expect(await keyExchangeOf('https://localhost:1')).toBe('unknown');
    expect(await keyExchangeOf('http://localhost')).toBe('unknown');
    expect(await keyExchangeOf('no address')).toBe('unknown');
  });

  it('needs a Node that knows it', () => {
    expect(knowsHybrid()).toBe(true);
    expect(knowsHybrid('a group that nobody knows')).toBe(false);
    expect(knowsHybrid(undefined, 'TLSv1.2')).toBe(false);
  });
});
