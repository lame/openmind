import { randomBytes } from 'node:crypto';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { spawn } from 'node:child_process';
import { isFields, isList, parseJson } from './json.ts';
import type { Files } from './tar.ts';
import type { AskAnswer, AskRequest, Ran, World, WranglerMore } from './world.ts';

const ASK_TIMEOUT_MS = 30_000;
const DOWNLOAD_TIMEOUT_MS = 120_000;

function isLocalHost(host: string): boolean {
  return host === 'localhost' || host === '127.0.0.1' || host === '::1' || host === '[::1]';
}

function allowedFor(address: string): boolean {
  try {
    const url = new URL(address);
    return url.protocol === 'https:' || isLocalHost(url.hostname);
  } catch {
    return false;
  }
}

interface SendInit {
  readonly method: string;
  readonly redirect: 'follow' | 'manual';
  readonly headers: Record<string, string>;
  readonly signal: AbortSignal;
}

async function send(address: string, init: SendInit): Promise<Response | null> {
  try {
    // eslint-disable-next-line no-restricted-globals -- The one place where a request leaves this computer
    const response = await fetch(address, init);
    return response;
  } catch {
    return null;
  }
}

async function askRequest(address: string, request: AskRequest): Promise<AskAnswer | null> {
  if (request.key !== undefined && !allowedFor(address)) {
    return null;
  }
  const headers: Record<string, string> = {};
  if (request.key !== undefined) {
    headers['Authorization'] = `Bearer ${request.key}`;
  }
  const response = await send(address, {
    method: request.method,
    redirect: 'manual',
    headers,
    signal: AbortSignal.timeout(ASK_TIMEOUT_MS),
  });
  if (response === null) {
    return null;
  }
  try {
    return { status: response.status, body: await response.text() };
  } catch {
    return null;
  }
}

async function downloadFile(address: string): Promise<Uint8Array | null> {
  const response = await send(address, {
    method: 'GET',
    redirect: 'follow',
    headers: {},
    signal: AbortSignal.timeout(DOWNLOAD_TIMEOUT_MS),
  });
  if (response?.ok !== true) {
    return null;
  }
  try {
    return new Uint8Array(await response.arrayBuffer());
  } catch {
    return null;
  }
}

function wranglerBin(): string {
  const require = createRequire(import.meta.url);
  const packagePath = require.resolve('wrangler/package.json');
  const parsed = parseJson(readFileSync(packagePath, 'utf8'));
  if (!isFields(parsed)) {
    throw new Error('Could not read the wrangler package.json. Install wrangler and try again.');
  }
  const bin = parsed['bin'];
  if (!isFields(bin) || typeof bin['wrangler'] !== 'string') {
    throw new Error('The wrangler package has no wrangler program. Run npm install again.');
  }
  return resolve(dirname(packagePath), bin['wrangler']);
}

interface ProcessAnswer {
  readonly code: number;
  readonly out: string;
  readonly err: string;
}

function collectProcess(
  child: ReturnType<typeof spawn>,
  more: WranglerMore | undefined,
): Promise<ProcessAnswer> {
  if (more?.is_talk === true) {
    return new Promise((done) => {
      child.on('error', (error: Error) => {
        done({ code: 1, out: '', err: error.message });
      });
      child.on('close', (code: number | null) => {
        done({ code: code ?? 1, out: '', err: '' });
      });
    });
  }
  return new Promise((done) => {
    if (child.stdout === null || child.stderr === null || child.stdin === null) {
      done({ code: 1, out: '', err: 'Wrangler was started without pipes.' });
      return;
    }
    const outChunks: Buffer[] = [];
    const errChunks: Buffer[] = [];
    child.stdout.on('data', (chunk: Buffer) => {
      outChunks.push(chunk);
    });
    child.stderr.on('data', (chunk: Buffer) => {
      errChunks.push(chunk);
    });
    child.on('error', (error: Error) => {
      done({ code: 1, out: '', err: error.message });
    });
    child.on('close', (code: number | null) => {
      done({
        code: code ?? 1,
        out: Buffer.concat(outChunks).toString('utf8'),
        err: Buffer.concat(errChunks).toString('utf8'),
      });
    });
    if (more?.stdin !== undefined) {
      child.stdin.end(more.stdin);
    } else {
      child.stdin.end();
    }
  });
}

function startWrangler(
  bin: string,
  args: readonly string[],
  env: NodeJS.ProcessEnv,
  more: WranglerMore | undefined,
): Promise<ProcessAnswer> {
  if (more?.is_talk === true) {
    const child = spawn(process.execPath, [bin, ...args], { env, stdio: 'inherit' });
    return collectProcess(child, more);
  }
  const child = spawn(process.execPath, [bin, ...args], { env, stdio: 'pipe' });
  return collectProcess(child, more);
}

function targetsOf(text: string): readonly string[] {
  const targets: string[] = [];
  for (const line of text.split('\n')) {
    if (line.trim() === '') {
      continue;
    }
    const parsed = parseJson(line);
    if (!isFields(parsed) || parsed['type'] !== 'deploy') {
      continue;
    }
    const list = parsed['targets'];
    if (!isList(list)) {
      continue;
    }
    for (const item of list) {
      if (typeof item === 'string') {
        targets.push(item);
      }
    }
  }
  return targets;
}

function deployedTo(path: string): readonly string[] {
  try {
    return targetsOf(readFileSync(path, 'utf8'));
  } catch {
    return [];
  }
}

async function runWrangler(args: readonly string[], more: WranglerMore | undefined): Promise<Ran> {
  const folder = mkdtempSync(join(tmpdir(), 'openmind-host-wrangler-'));
  const outputPath = join(folder, 'output.json');
  const env: NodeJS.ProcessEnv = {
    ...process.env,
    WRANGLER_OUTPUT_FILE_PATH: outputPath,
  };
  if (more?.account !== undefined) {
    env['CLOUDFLARE_ACCOUNT_ID'] = more.account;
  }
  try {
    const result = await startWrangler(wranglerBin(), args, env, more);
    return { ...result, deployed_to: deployedTo(outputPath) };
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function writeFiles(folder: string, files: Files): void {
  for (const [path, bytes] of files) {
    const target = join(folder, path);
    mkdirSync(dirname(target), { recursive: true });
    writeFileSync(target, bytes);
  }
}

async function unpacked<T>(files: Files, work: (folder: string) => Promise<T>): Promise<T> {
  const folder = mkdtempSync(join(tmpdir(), 'openmind-host-'));
  try {
    writeFiles(folder, files);
    return await work(folder);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}

function readBytes(path: string): Uint8Array | null {
  try {
    return new Uint8Array(readFileSync(path));
  } catch {
    return null;
  }
}

async function waitFor(ms: number): Promise<void> {
  await new Promise<void>((done) => {
    setTimeout(done, ms);
  });
}

export const realWorld: World = {
  wrangler: runWrangler,
  ask: askRequest,
  download: downloadFile,
  read: readBytes,
  unpacked,
  random: (bytes: number) => new Uint8Array(randomBytes(bytes)),
  // eslint-disable-next-line no-restricted-syntax -- The one place where the clock is read
  now: () => Date.now(),
  wait: waitFor,
  say: (line: string) => {
    process.stdout.write(`${line}\n`);
  },
};
