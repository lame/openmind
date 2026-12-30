import { createServer } from 'node:http';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { unstable_startWorker } from 'wrangler';

/** A provider with every kind of bad day. */
const provider = createServer((request, response) => {
  const chunks: Buffer[] = [];
  request.on('data', (chunk: Buffer) => chunks.push(chunk));
  request.on('end', () => {
    const body = Buffer.concat(chunks).toString();
    switch (request.url ?? '') {
      case '/echo':
        response.writeHead(201, { 'X-Answer': 'yes' });
        response.end(`${request.method ?? ''} ${String(request.headers['x-test'])} ${body}`);
        break;
      case '/empty':
        response.writeHead(204).end();
        break;
      case '/moved':
        response.writeHead(302, { Location: '/echo' }).end();
        break;
      case '/large':
        response.end('x'.repeat(2_000));
        break;
      case '/slow-body':
        response.write('begin');
        break;
      case '/lost':
        request.socket.destroy();
        break;
      default: // never answers
    }
  });
});

// The usual test server passes each call through Node, which follows redirects and hides lost
// connections. This one lets the runtime call out by itself.
const start = () =>
  unstable_startWorker({
    config: 'tests/worker/wrangler.jsonc',
    dev: { logLevel: 'none', server: { port: 0 }, inspector: false, persist: false, watch: false },
  });
let server: Awaited<ReturnType<typeof start>>;
let address = '';
beforeAll(async () => {
  await new Promise<void>((ready) => provider.listen(0, '127.0.0.1', ready));
  const bound = provider.address();
  address = `http://127.0.0.1:${typeof bound === 'object' && bound ? bound.port : 0}`;
  server = await start();
});
afterAll(async () => {
  provider.closeAllConnections();
  provider.close();
  await server.dispose();
});

const call = async (path: string, more: Record<string, string> = {}) => {
  const query = new URLSearchParams({ to: address + path, ...more });
  return (await server.fetch(`http://worker/call?${query.toString()}`)).text();
};

describe('a call to the outside', () => {
  it('carries the method, headers and body, and brings the answer back', async () => {
    expect(await call('/echo')).toBe('201 yes GET one ');
    expect(await call('/echo', { method: 'POST' })).toBe('201 yes POST one hello');
    expect(await call('/empty')).toBe('204 - ');
  });

  it('does not follow a redirect', async () => {
    expect(await call('/moved')).toBe('302 - ');
  });

  it('says why there is no answer', async () => {
    expect(await call('/large')).toBe('TooLarge { status: 200 }');
    expect(await call('/silent', { ms: '200' })).toBe('TimedOut');
    expect(await call('/slow-body', { ms: '200' })).toBe('TimedOut');
    expect(await call('/lost')).toBe('ConnectionLost');
  });
});
