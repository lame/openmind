import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { createSecureContext, DEFAULT_MAX_VERSION } from 'node:tls';
import { text } from 'node:stream/consumers';
import { setTimeout as pause } from 'node:timers/promises';
import { findChrome, openChrome } from './check/chrome.ts';
import { EXIT, Failure } from './failure.ts';
import type { Answer, Asked, Listening, World } from './world.ts';

const { env, platform, stdin, stdout, stderr } = process;

/** Node leaves the field away where there is no terminal. */
const isTerminal = ({ isTTY }: { readonly isTTY?: boolean }) => isTTY === true;

const TIMEOUT = 30_000;

async function reach(address: string, rules: RequestInit): Promise<Response> {
  try {
    // eslint-disable-next-line no-restricted-globals -- the one place that reaches the network
    return await fetch(address, rules);
  } catch (failure) {
    throw new Error(reason(failure), { cause: failure });
  }
}

/** Such as `ENOTFOUND` or `SELF_SIGNED_CERT_IN_CHAIN`, which `fetch` hides one level below. */
function reason(failure: unknown): string {
  const inner =
    failure instanceof Error && failure.cause instanceof Error ? failure.cause : failure;
  if (!(inner instanceof Error)) {
    return String(inner);
  }
  return 'code' in inner && typeof inner.code === 'string' ? inner.code : inner.message;
}

/** Node does it by itself from 22.20 and 24.5 on, with every address that can. */
function knowsHybrid(): boolean {
  try {
    createSecureContext({ ecdhCurve: 'X25519MLKEM768' });
    return DEFAULT_MAX_VERSION === 'TLSv1.3';
  } catch {
    return false;
  }
}

async function ask(address: string, asked: Asked): Promise<Answer> {
  // An instance never sends a program elsewhere, and a token must not go there.
  const rules: RequestInit = { ...asked, redirect: 'manual', signal: AbortSignal.timeout(TIMEOUT) };
  const response = await reach(address, rules);
  const retry = Number(response.headers.get('Retry-After') ?? Number.NaN);
  return {
    status: response.status,
    retryAfter: Number.isFinite(retry) ? retry : null,
    body: await response.text(),
  };
}

/** Windows refuses for a moment while another command reads or replaces the same file. */
function whileBusy<T>(work: () => T): T {
  for (let left = 5; ; left -= 1) {
    try {
      return work();
    } catch (failure) {
      if (left === 0 || platform !== 'win32' || reason(failure) === 'ENOENT') {
        throw failure;
      }
      Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, 50);
    }
  }
}

function read(path: string): string | null {
  try {
    return whileBusy(() => readFileSync(path, 'utf8'));
  } catch {
    return null;
  }
}

function keep(path: string, content: string | null): void {
  if (content === null) {
    rmSync(path, { force: true });
    return;
  }
  mkdirSync(dirname(path), { recursive: true, mode: 0o700 });
  // Whole or not at all, also when two commands write at once.
  const draft = `${path}.${randomBytes(6).toString('hex')}.draft`;
  try {
    writeFileSync(draft, content, { mode: 0o600 });
    whileBusy(() => {
      renameSync(draft, path);
    });
  } finally {
    // Only there if something went wrong. It can hold a token.
    rmSync(draft, { force: true });
  }
}

function list(folder: string): readonly string[] {
  try {
    return readdirSync(folder);
  } catch {
    return [];
  }
}

const given = (value: string | undefined) => (value === undefined || value === '' ? null : value);

function folders(): World['folders'] {
  const own = given(env['OPENMIND_CONFIG_DIR']);
  if (own !== null) {
    return { settings: own, cache: join(own, 'cache') };
  }
  if (platform === 'win32') {
    const local = given(env['LOCALAPPDATA']) ?? join(homedir(), 'AppData', 'Local');
    return { settings: join(local, 'openmind'), cache: join(local, 'openmind', 'cache') };
  }
  return {
    settings: join(given(env['XDG_CONFIG_HOME']) ?? join(homedir(), '.config'), 'openmind'),
    cache: join(given(env['XDG_CACHE_HOME']) ?? join(homedir(), '.cache'), 'openmind'),
  };
}

function browse(address: string): void {
  const [program, words]: readonly [string, readonly string[]] =
    platform === 'darwin'
      ? ['open', [address]]
      : platform === 'win32'
        ? ['rundll32', ['url.dll,FileProtocolHandler', address]]
        : ['xdg-open', [address]];
  // If it can't be opened, the address was printed.
  spawn(program, words, { stdio: 'ignore', detached: true })
    .on('error', () => undefined)
    .unref();
}

async function openBrowser(named: string | undefined) {
  const path = findChrome(named);
  const none = (why: string) =>
    new Failure(EXIT.usage, 'no_browser', why, {
      next: ['Install Chrome, Chromium or Edge, or name one with --browser.'],
    });
  if (path === null) {
    throw none(named === undefined ? 'No browser is installed here.' : `${named} is not there.`);
  }
  return openChrome(path).catch((failure: unknown) => {
    throw none(`${path} does not start: ${reason(failure)}.`);
  });
}

const DONE = `<!doctype html><meta charset="utf-8"><title>Openmind</title>
<p>You can close this page and go back to the program.</p>`;

function listen(state: string, milliseconds: number): Promise<Listening> {
  return new Promise((resolve, reject) => {
    let answered: (said: URLSearchParams | null) => void = () => undefined;
    const answer = new Promise<URLSearchParams | null>((done) => {
      answered = done;
    });
    const timer = setTimeout(() => {
      answered(null);
    }, milliseconds);
    const server = createServer((asked, reply) => {
      // Any program here can send anything, also what is no address at all.
      const [path, query = ''] = (asked.url ?? '').split('?');
      const said = new URLSearchParams(query);
      const isBack = path === '/back' && said.get('state') === state;
      reply.writeHead(isBack ? 200 : 404, {
        'Content-Type': 'text/html; charset=utf-8',
        'Content-Security-Policy': "default-src 'none'",
        'Referrer-Policy': 'no-referrer',
        Connection: 'close',
      });
      reply.end(isBack ? DONE : '');
      if (isBack) {
        answered(said);
      }
    });
    server.on('error', reject);
    // Only this computer can reach it.
    server.listen(0, '127.0.0.1', () => {
      const bound = server.address();
      const port = typeof bound === 'object' && bound !== null ? bound.port : 0;
      const close = () => {
        clearTimeout(timer);
        server.close();
        // A browser may hold one open that it never used.
        server.closeAllConnections();
      };
      resolve({ address: `http://127.0.0.1:${port}/back`, answer, close });
    });
  });
}

async function question(asked: string): Promise<string> {
  const reader = createInterface({ input: stdin, output: stderr });
  try {
    return await reader.question(asked);
  } finally {
    reader.close();
  }
}

// Such as `openmind search | head`, which stops reading early.
stdout.on('error', () => undefined);

/** The real world: this computer, its network and its clock. */
export const real: World = {
  env: { ...env, OPENMIND_OS: platform },
  isWatched: isTerminal(stdout),
  canAnswer: isTerminal(stdin) && isTerminal(stderr),
  out: (line) => void stdout.write(`${line}\n`),
  err: (line) => void stderr.write(`${line}\n`),
  input: () => (isTerminal(stdin) ? Promise.resolve('') : text(stdin)),
  question,
  read,
  keep,
  list,
  folders: folders(),
  join,
  knowsHybrid,
  ask,
  // eslint-disable-next-line no-restricted-syntax -- the one place where the time comes in
  now: () => Date.now(),
  wait: (milliseconds) => pause(milliseconds),
  random: () => randomBytes(32).toString('base64url'),
  hash: (words) => createHash('sha256').update(words).digest('base64url'),
  browse,
  openBrowser,
  listen,
};
