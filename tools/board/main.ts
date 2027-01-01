import { execFile } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer, type Server } from 'node:http';
import { join } from 'node:path';
import { parseArgs } from 'node:util';
import { QUERY, readAll } from './github.ts';
import { readPlan } from './plan.ts';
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

const TIMEOUT_MS = 30_000;
const MAX_BUFFER = 32 * 1024 * 1024;
const REFRESH_MS = 60_000;
const RETRY_MS = 30_000;
const DEFAULT_PORT = 8788;
const DEFAULT_REPO = 'lame/openmind';

interface Options {
  readonly port: number;
  readonly repo: string;
  readonly address: string | null;
}

function options(args: readonly string[]): Options | string {
  try {
    const parsed = parseArgs({
      args: [...args],
      options: {
        port: { type: 'string', default: String(DEFAULT_PORT) },
        repo: { type: 'string', default: DEFAULT_REPO },
        address: { type: 'string' },
      },
      allowPositionals: false,
      strict: true,
    });
    const port = Number(parsed.values.port);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      return 'The port must be a whole number from 1 to 65535.';
    }
    const repo = parsed.values.repo;
    if (!/^[^/\s]+\/[^/\s]+$/.test(repo)) {
      return 'The repository must look like owner/name.';
    }
    const address = parsed.values.address ?? null;
    if (address !== null && !isOneAddress(address)) {
      return 'The address must be one IPv4 address of this computer, not loopback, 0.x, multicast or higher.';
    }
    return { port, repo, address };
  } catch (failure: unknown) {
    return failure instanceof Error ? failure.message : String(failure);
  }
}

function run(command: string, args: readonly string[]): Promise<string> {
  return new Promise((resolve, reject) => {
    execFile(
      command,
      [...args],
      { timeout: TIMEOUT_MS, maxBuffer: MAX_BUFFER },
      (error, stdout, stderr) => {
        if (error === null) {
          resolve(stdout);
        } else {
          reject(new Error(failureText(command, error, stderr)));
        }
      },
    );
  });
}

function askPages(
  owner: string,
  name: string,
  issuesAfter: string | null,
  pullsAfter: string | null,
): Promise<string> {
  const args = [
    'api',
    'graphql',
    '-f',
    `query=${QUERY}`,
    '-f',
    `owner=${owner}`,
    '-f',
    `name=${name}`,
  ];
  if (issuesAfter !== null) {
    args.push('-f', `issuesAfter=${issuesAfter}`);
  }
  if (pullsAfter !== null) {
    args.push('-f', `pullsAfter=${pullsAfter}`);
  }
  return run('gh', args);
}

async function readSource(repo: string): Promise<Source> {
  const slash = repo.indexOf('/');
  const owner = repo.slice(0, slash);
  const name = repo.slice(slash + 1);
  const planText = await run('gh', [
    'api',
    `repos/${repo}/contents/docs/plan.md`,
    '-H',
    'Accept: application/vnd.github.raw+json',
  ]);
  const everything = await readAll((issuesAfter, pullsAfter) =>
    askPages(owner, name, issuesAfter, pullsAfter),
  );
  return {
    repo,
    plan: readPlan(planText),
    issues: everything.issues,
    pulls: everything.pulls,
  };
}

function pageFiles(): Files {
  const folder = join(import.meta.dirname, 'page');
  const read = (name: string): string => readFileSync(join(folder, name), 'utf8');
  return new Map<string, ServerFile>([
    ['/index.html', { body: read('index.html'), type: 'text/html; charset=utf-8' }],
    ['/page.css', { body: read('page.css'), type: 'text/css; charset=utf-8' }],
    ['/page.js', { body: read('page.js'), type: 'text/javascript; charset=utf-8' }],
    ['/day.js', { body: read('day.js'), type: 'text/javascript; charset=utf-8' }],
  ]);
}

function clock(): Date {
  // eslint-disable-next-line no-restricted-syntax -- The one place where the clock is read
  return new Date();
}

function listen(server: Server, port: number, host: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const failed = (failure: Error): void => {
      server.off('listening', started);
      reject(failure);
    };
    const started = (): void => {
      server.off('error', failed);
      resolve();
    };
    server.once('error', failed);
    server.once('listening', started);
    server.listen(port, host);
  });
}

function codeOf(failure: unknown): string {
  if (failure instanceof Error && 'code' in failure && typeof failure.code === 'string') {
    return failure.code;
  }
  return '';
}

/** Its network can come up later than this program, so it tries until the address is there. */
function startAddress(feed: Feed, files: Files, port: number, address: string): void {
  let reported = false;
  const attempt = async (): Promise<void> => {
    const server = createServer(handler(feed, files));
    try {
      await listen(server, port, address);
      console.log(`http://${address}:${port}/`);
    } catch (failure: unknown) {
      if (!reported) {
        reported = true;
        const code = codeOf(failure) === '' ? 'ERROR' : codeOf(failure);
        console.error(`Can't listen on ${address} yet: ${code}. Trying again every 30 seconds.`);
      }
      setTimeout(() => {
        void attempt();
      }, RETRY_MS);
    }
  };
  void attempt();
}

let lastFailure: string | null = null;

async function refreshAndReport(feed: Feed): Promise<void> {
  await feed.refresh();
  const failed = feed.answer().failed;
  const changed = failed !== lastFailure;
  lastFailure = failed;
  if (failed !== null && changed) {
    console.error(failed);
  }
}

async function main(): Promise<void> {
  const parsed = options(process.argv.slice(2));
  if (typeof parsed === 'string') {
    console.error(parsed);
    process.exitCode = 1;
    return;
  }
  const feed = makeFeed(() => readSource(parsed.repo), clock);
  const files = pageFiles();
  const server = createServer(handler(feed, files));
  try {
    await listen(server, parsed.port, '127.0.0.1');
  } catch (failure: unknown) {
    const reason =
      codeOf(failure) === 'EADDRINUSE'
        ? `Port ${parsed.port} on 127.0.0.1 is already in use.`
        : `Could not listen on 127.0.0.1:${parsed.port}: ${failure instanceof Error ? failure.message : String(failure)}`;
    console.error(reason);
    process.exitCode = 1;
    return;
  }
  console.log(`http://127.0.0.1:${parsed.port}/`);
  void refreshAndReport(feed);
  setInterval(() => {
    void refreshAndReport(feed);
  }, REFRESH_MS);
  if (parsed.address !== null) {
    startAddress(feed, files, parsed.port, parsed.address);
  }
}

main().catch((failure: unknown) => {
  console.error(failure instanceof Error ? failure.message : String(failure));
  process.exitCode = 1;
});
