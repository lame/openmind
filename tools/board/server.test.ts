import {
  createServer,
  request as httpRequest,
  type IncomingHttpHeaders,
  type Server,
} from 'node:http';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import type { Source } from './progress.ts';
import {
  failureText,
  handler,
  isOneAddress,
  makeFeed,
  type Feed,
  type Files,
  type ServerFile,
} from './server.ts';

const SOURCE: Source = {
  repo: 'o/r',
  plan: { checks: [], epics: [], problems: [] },
  issues: [],
  pulls: [],
};

const CSP =
  "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

function expectSecurity(headers: IncomingHttpHeaders): void {
  expect(headers['cache-control']).toBe('no-store');
  expect(headers['x-content-type-options']).toBe('nosniff');
  expect(headers['referrer-policy']).toBe('no-referrer');
  expect(headers['content-security-policy']).toBe(CSP);
}

describe('isOneAddress', () => {
  it('refuses loopback, 0.x, multicast and higher, and non IPv4', () => {
    expect(isOneAddress('100.64.0.1')).toBe(true);
    expect(isOneAddress('192.168.1.20')).toBe(true);
    expect(isOneAddress('172.16.0.1')).toBe(true);
    expect(isOneAddress('128.0.0.1')).toBe(true);
    expect(isOneAddress('127.0.0.1')).toBe(false);
    expect(isOneAddress('127.255.255.255')).toBe(false);
    expect(isOneAddress('0.0.0.0')).toBe(false);
    expect(isOneAddress('0.1.2.3')).toBe(false);
    expect(isOneAddress('224.0.0.1')).toBe(false);
    expect(isOneAddress('239.255.255.255')).toBe(false);
    expect(isOneAddress('255.255.255.255')).toBe(false);
    expect(isOneAddress('0')).toBe(false);
    expect(isOneAddress('::')).toBe(false);
    expect(isOneAddress('localhost')).toBe(false);
    expect(isOneAddress('')).toBe(false);
  });
});

describe('failureText', () => {
  it('explains a missing command', () => {
    const failure = Object.assign(new Error('spawn gh ENOENT'), { code: 'ENOENT' });
    expect(failureText('gh', failure, '')).toBe(
      'gh was not found. Install it and sign in with: gh auth login',
    );
  });

  it('explains a command that did not answer in time', () => {
    const failure = Object.assign(new Error('killed'), { killed: true });
    expect(failureText('gh', failure, '')).toBe('gh did not answer within 30 seconds.');
  });

  it('uses the first non-empty line of stderr', () => {
    const failure = new Error('Command failed: gh api --token secret');
    expect(failureText('gh', failure, '\n  bad credentials  \nsecond line\n')).toBe(
      'bad credentials',
    );
  });

  it('gives a short message without the arguments when stderr is empty', () => {
    const failure = new Error('Command failed: gh api --token secret');
    const text = failureText('gh', failure, '   \n');
    expect(text).not.toContain('secret');
    expect(text).not.toContain('api');
    expect(text).toBe('The gh command failed.');
  });
});

describe('makeFeed', () => {
  const clock = (): Date => new Date('2026-01-01T00:00:00Z');

  it('keeps the last good board when a read fails, and clears the failure later', async () => {
    let fails = false;
    const feed = makeFeed(
      () => (fails ? Promise.reject(new Error('boom')) : Promise.resolve(SOURCE)),
      clock,
    );
    expect(feed.answer()).toEqual({ board: null, failed: null });
    await feed.refresh();
    const good = feed.answer();
    expect(good.board?.readAt).toBe('2026-01-01T00:00:00.000Z');
    expect(good.failed).toBeNull();
    fails = true;
    await feed.refresh();
    const bad = feed.answer();
    expect(bad.board).toBe(good.board);
    expect(bad.failed).toBe('boom');
    fails = false;
    await feed.refresh();
    expect(feed.answer().failed).toBeNull();
  });

  it('never runs two reads at once; the second waits for the first', async () => {
    let reads = 0;
    let finish: (source: Source) => void = () => undefined;
    const feed = makeFeed(() => {
      reads += 1;
      return new Promise<Source>((resolve) => {
        finish = resolve;
      });
    }, clock);
    const first = feed.refresh();
    const second = feed.refresh();
    expect(reads).toBe(1);
    expect(second).toBe(first);
    finish(SOURCE);
    await Promise.all([first, second]);
    expect(feed.answer().board).not.toBeNull();
    const third = feed.refresh();
    expect(reads).toBe(2);
    finish(SOURCE);
    await third;
    expect(feed.answer().board).not.toBeNull();
  });
});

describe('handler', () => {
  const files: Files = new Map<string, ServerFile>([
    [
      '/index.html',
      { body: '<!doctype html><title>Board</title>', type: 'text/html; charset=utf-8' },
    ],
    ['/page.css', { body: 'body { color: red; }', type: 'text/css; charset=utf-8' }],
    ['/page.js', { body: 'console.log(1);', type: 'text/javascript; charset=utf-8' }],
    ['/day.js', { body: 'export const DAY_MS = 1;', type: 'text/javascript; charset=utf-8' }],
  ]);
  let server: Server | undefined;
  let port = 0;
  let feed: Feed;

  beforeAll(async () => {
    feed = makeFeed(
      () => Promise.resolve(SOURCE),
      () => new Date('2026-01-01T00:00:00Z'),
    );
    await feed.refresh();
    const created = createServer(handler(feed, files));
    await new Promise<void>((resolve, reject) => {
      created.once('error', reject);
      created.listen(0, '127.0.0.1', () => {
        resolve();
      });
    });
    server = created;
    const address = created.address();
    if (address !== null && typeof address === 'object') {
      port = address.port;
    }
  });

  afterAll(() => {
    server?.closeAllConnections();
    server?.close();
  });

  interface Reply {
    readonly status: number;
    readonly headers: IncomingHttpHeaders;
    readonly body: string;
  }

  function ask(method: string, path: string): Promise<Reply> {
    return new Promise((resolve, reject) => {
      const options = { host: '127.0.0.1', port, method, path, agent: false };
      const request = httpRequest(options, (response) => {
        const chunks: Buffer[] = [];
        response.on('data', (chunk: Buffer) => {
          chunks.push(chunk);
        });
        response.on('end', () => {
          resolve({
            status: response.statusCode ?? 0,
            headers: response.headers,
            body: Buffer.concat(chunks).toString('utf8'),
          });
        });
      });
      request.on('error', reject);
      request.end();
    });
  }

  it('answers / with index.html and the security headers', async () => {
    const reply = await ask('GET', '/');
    expect(reply.status).toBe(200);
    expect(reply.headers['content-type']).toBe('text/html; charset=utf-8');
    expect(reply.body).toBe('<!doctype html><title>Board</title>');
    expectSecurity(reply.headers);
  });

  it('answers the stylesheet and the script', async () => {
    const css = await ask('GET', '/page.css');
    expect(css.status).toBe(200);
    expect(css.headers['content-type']).toBe('text/css; charset=utf-8');
    expect(css.body).toBe('body { color: red; }');
    expectSecurity(css.headers);
    const js = await ask('GET', '/page.js?x=1');
    expect(js.status).toBe(200);
    expect(js.headers['content-type']).toBe('text/javascript; charset=utf-8');
    expect(js.body).toBe('console.log(1);');
    expectSecurity(js.headers);
    const day = await ask('GET', '/day.js');
    expect(day.status).toBe(200);
    expect(day.headers['content-type']).toBe('text/javascript; charset=utf-8');
    expect(day.body).toBe('export const DAY_MS = 1;');
    expectSecurity(day.headers);
  });

  it('answers /api/board with the feed answer', async () => {
    const reply = await ask('GET', '/api/board');
    expect(reply.status).toBe(200);
    expect(reply.headers['content-type']).toBe('application/json; charset=utf-8');
    const answer: unknown = JSON.parse(reply.body);
    expect(answer).toEqual(feed.answer());
    expectSecurity(reply.headers);
    expect(reply.body).toContain('"readAt"');
  });

  it('answers favicon with 204, unknown paths with 404 and other methods with 405', async () => {
    const icon = await ask('GET', '/favicon.ico');
    expect(icon.status).toBe(204);
    expect(icon.body).toBe('');
    expectSecurity(icon.headers);
    const missing = await ask('GET', '/index.html');
    expect(missing.status).toBe(404);
    expectSecurity(missing.headers);
    const other = await ask('GET', '/not-there');
    expect(other.status).toBe(404);
    expectSecurity(other.headers);
    const post = await ask('POST', '/');
    expect(post.status).toBe(405);
    expectSecurity(post.headers);
    const put = await ask('PUT', '/api/board');
    expect(put.status).toBe(405);
    expectSecurity(put.headers);
  });

  it('answers HEAD without a body and with the GET headers', async () => {
    const page = await ask('HEAD', '/');
    expect(page.status).toBe(200);
    expect(page.body).toBe('');
    expect(page.headers['content-type']).toBe('text/html; charset=utf-8');
    expectSecurity(page.headers);
    const board = await ask('HEAD', '/api/board');
    expect(board.status).toBe(200);
    expect(board.body).toBe('');
    expect(board.headers['content-type']).toBe('application/json; charset=utf-8');
    expectSecurity(board.headers);
  });
});
