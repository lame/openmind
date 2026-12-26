import { spawn } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline/promises';
import { text } from 'node:stream/consumers';
import { setTimeout as pause } from 'node:timers/promises';
import type { Answer, Asked, Listening, World } from './world.ts';

const { env, platform, stdin, stdout, stderr } = process;

/** Node leaves the field away where there is no terminal. */
const isTerminal = ({ isTTY }: { readonly isTTY?: boolean }) => isTTY === true;

const TIMEOUT = 30_000;

async function ask(address: string, asked: Asked): Promise<Answer> {
  // An instance never sends a program elsewhere, and a token must not go there.
  const rules: RequestInit = { ...asked, redirect: 'manual', signal: AbortSignal.timeout(TIMEOUT) };
  // eslint-disable-next-line no-restricted-globals -- the one place that reaches the network
  const response = await fetch(address, rules);
  const retry = Number(response.headers.get('Retry-After') ?? Number.NaN);
  return {
    status: response.status,
    retryAfter: Number.isFinite(retry) ? retry : null,
    body: await response.text(),
  };
}

function read(path: string): string | null {
  try {
    return readFileSync(path, 'utf8');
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
  const draft = `${path}.${randomBytes(6).toString('hex')}`;
  writeFileSync(draft, content, { mode: 0o600 });
  renameSync(draft, path);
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

const DONE = `<!doctype html><meta charset="utf-8"><title>Openmind</title>
<p>You can close this page and go back to the program.</p>`;

function listen(milliseconds: number): Promise<Listening> {
  return new Promise((resolve, reject) => {
    let answered: (said: URLSearchParams | null) => void = () => undefined;
    const answer = new Promise<URLSearchParams | null>((done) => {
      answered = done;
    });
    const timer = setTimeout(() => {
      answered(null);
    }, milliseconds);
    const server = createServer((asked, reply) => {
      const url = new URL(asked.url ?? '/', 'http://127.0.0.1');
      const isBack = url.pathname === '/back';
      reply.writeHead(isBack ? 200 : 404, {
        'Content-Type': 'text/html; charset=utf-8',
        'Content-Security-Policy': "default-src 'none'",
        'Referrer-Policy': 'no-referrer',
        Connection: 'close',
      });
      reply.end(isBack ? DONE : '');
      if (isBack) {
        answered(url.searchParams);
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
  folders: folders(),
  join,
  ask,
  // eslint-disable-next-line no-restricted-syntax -- the one place where the time comes in
  now: () => Date.now(),
  wait: (milliseconds) => pause(milliseconds),
  random: () => randomBytes(32).toString('base64url'),
  hash: (words) => createHash('sha256').update(words).digest('base64url'),
  browse,
  listen,
};
