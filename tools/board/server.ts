import type { IncomingMessage, ServerResponse } from 'node:http';
import { isIPv4 } from 'node:net';
import { makeBoard, type Board, type Source } from './progress.ts';

/** What the page reads from /api/board. */
export interface Answer {
  readonly board: Board | null;
  readonly failed: string | null;
}

/** Holds the last good board and refreshes it. */
export interface Feed {
  refresh(): Promise<void>;
  answer(): Answer;
}

/** One page file held in memory. */
export interface ServerFile {
  readonly body: string;
  readonly type: string;
}

/** The page files by path. */
export type Files = ReadonlyMap<string, ServerFile>;

function shortMessage(failure: unknown): string {
  if (failure instanceof Error && failure.message.trim() !== '') {
    return failure.message.trim().split('\n')[0] ?? failure.message.trim();
  }
  const text = String(failure).trim();
  return text === '' ? 'The read failed.' : text;
}

/** Makes a feed that reads a source, and keeps the last good board when a read fails. */
export function makeFeed(read: () => Promise<Source>, clock: () => Date): Feed {
  let board: Board | null = null;
  let failed: string | null = null;
  let running: Promise<void> | null = null;
  const refresh = async (): Promise<void> => {
    try {
      const source = await read();
      board = makeBoard(source, clock());
      failed = null;
    } catch (failure: unknown) {
      failed = shortMessage(failure);
    }
  };
  return {
    refresh(): Promise<void> {
      if (running !== null) {
        return running;
      }
      running = refresh().finally(() => {
        running = null;
      });
      return running;
    },
    answer(): Answer {
      return { board, failed };
    },
  };
}

/** True for one IPv4 address of this computer, not loopback, 0.x, multicast or higher. */
export function isOneAddress(address: string): boolean {
  if (!isIPv4(address)) {
    return false;
  }
  const first = Number(address.split('.')[0]);
  return first !== 0 && first !== 127 && first < 224;
}

function codeOf(failure: unknown): string {
  if (
    typeof failure === 'object' &&
    failure !== null &&
    'code' in failure &&
    typeof failure.code === 'string'
  ) {
    return failure.code;
  }
  return '';
}

function killedOf(failure: unknown): boolean {
  return (
    typeof failure === 'object' &&
    failure !== null &&
    'killed' in failure &&
    failure.killed === true
  );
}

function firstLine(text: string): string | null {
  for (const line of text.split(/\r?\n/)) {
    const trimmed = line.trim();
    if (trimmed !== '') {
      return trimmed;
    }
  }
  return null;
}

/** A short reason of a failed command, without its arguments. */
export function failureText(command: string, failure: unknown, stderr: string): string {
  if (codeOf(failure) === 'ENOENT') {
    return `${command} was not found. Install it and sign in with: ${command} auth login`;
  }
  if (killedOf(failure)) {
    return `${command} did not answer within 30 seconds.`;
  }
  const line = firstLine(stderr);
  if (line !== null) {
    return line;
  }
  return `The ${command} command failed.`;
}

const SECURITY: Record<string, string> = {
  'Cache-Control': 'no-store',
  'X-Content-Type-Options': 'nosniff',
  'Referrer-Policy': 'no-referrer',
  'Content-Security-Policy':
    "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
};

interface Outgoing {
  readonly status: number;
  readonly headers: Record<string, string>;
  readonly body: string;
}

function send(response: ServerResponse, method: string, outgoing: Outgoing): void {
  response.writeHead(outgoing.status, { ...SECURITY, ...outgoing.headers });
  response.end(method === 'HEAD' ? undefined : outgoing.body);
}

function fileFor(files: Files, route: string): ServerFile | undefined {
  if (route === '/') {
    return files.get('/index.html') ?? files.get('index.html');
  }
  if (route === '/page.css' || route === '/page.js' || route === '/day.js') {
    return files.get(route) ?? files.get(route.slice(1));
  }
  return undefined;
}

function reply(request: IncomingMessage, response: ServerResponse, feed: Feed, files: Files): void {
  const method = request.method ?? 'GET';
  const path = (request.url ?? '/').split('?')[0] ?? '/';
  if (method !== 'GET' && method !== 'HEAD') {
    send(response, method, {
      status: 405,
      headers: { Allow: 'GET, HEAD' },
      body: 'Method not allowed.\n',
    });
    return;
  }
  if (path === '/api/board') {
    send(response, method, {
      status: 200,
      headers: { 'Content-Type': 'application/json; charset=utf-8' },
      body: JSON.stringify(feed.answer()),
    });
    return;
  }
  if (path === '/favicon.ico') {
    send(response, method, { status: 204, headers: {}, body: '' });
    return;
  }
  const file = fileFor(files, path);
  if (file === undefined) {
    send(response, method, {
      status: 404,
      headers: { 'Content-Type': 'text/plain; charset=utf-8' },
      body: 'Not found.\n',
    });
    return;
  }
  send(response, method, {
    status: 200,
    headers: { 'Content-Type': file.type },
    body: file.body,
  });
}

/** The HTTP handler of the board. */
export function handler(
  feed: Feed,
  files: Files,
): (request: IncomingMessage, response: ServerResponse) => void {
  return (request, response) => {
    reply(request, response, feed, files);
  };
}
