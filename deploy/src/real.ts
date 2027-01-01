import { randomBytes } from 'node:crypto';
import {
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmdirSync,
  rmSync,
  unlinkSync,
  writeFileSync,
} from 'node:fs';
import { lookup } from 'node:dns/promises';
import { request as httpRequest, type IncomingMessage } from 'node:http';
import { request as httpsRequest } from 'node:https';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { dirname, join, resolve, sep } from 'node:path';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline/promises';
import { isFields, isList, parseJson } from './json.ts';
import { keyExchangeOf, knowsHybrid } from './key-exchange.ts';
import { Stopped } from './stopped.ts';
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

function readAnswer(answer: IncomingMessage, done: (answer: AskAnswer | null) => void): void {
  const chunks: Buffer[] = [];
  answer.on('data', (chunk: Buffer) => {
    chunks.push(chunk);
  });
  answer.on('error', () => {
    done(null);
  });
  answer.on('end', () => {
    done({ status: answer.statusCode ?? 0, body: Buffer.concat(chunks).toString('utf8') });
  });
}

function askHeaders(request: AskRequest): Record<string, string> {
  const headers: Record<string, string> = {};
  if (request.key !== undefined) {
    headers['Authorization'] = `Bearer ${request.key}`;
  }
  if (request.body !== undefined) {
    headers['Content-Type'] = 'application/json';
    headers['Content-Length'] = String(Buffer.byteLength(request.body, 'utf8'));
  }
  return headers;
}

/** Not with fetch, which gives up after five minutes without an answer, whatever it is told. */
async function askRequest(address: string, request: AskRequest): Promise<AskAnswer | null> {
  if (!allowedFor(address)) {
    return null;
  }
  const url = new URL(address);
  const begin = url.protocol === 'https:' ? httpsRequest : httpRequest;
  return await new Promise((done) => {
    const asked = begin(
      url,
      {
        method: request.method,
        headers: askHeaders(request),
        signal: AbortSignal.timeout(request.patience_ms ?? ASK_TIMEOUT_MS),
      },
      (answer) => {
        readAnswer(answer, done);
      },
    );
    asked.on('error', () => {
      done(null);
    });
    asked.end(request.body);
  });
}

async function leadsSomewhere(host: string): Promise<boolean> {
  try {
    await lookup(host);
    return true;
  } catch {
    return false;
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

async function readLine(): Promise<string> {
  const line = createInterface({ input: process.stdin, output: process.stdout });
  try {
    return await line.question('');
  } finally {
    line.close();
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

const IGNORED: ReadonlySet<string> = new Set(['.git', 'node_modules']);

function isSafeRelative(path: string): boolean {
  if (path === '' || path.startsWith('/') || path.includes('\\') || path.includes('\0')) {
    return false;
  }
  return path.split('/').every((part) => part !== '' && part !== '.' && part !== '..');
}

function isIgnored(path: string): boolean {
  return path.split('/').some((part) => IGNORED.has(part));
}

function checkedPath(root: string, path: string): string {
  if (!isSafeRelative(path)) {
    throw new Stopped(`The path ${path} is not a safe path inside the folder.`);
  }
  const target = resolve(root, path);
  if (target !== root && !target.startsWith(`${root}${sep}`)) {
    throw new Stopped(`The path ${path} leaves the folder.`);
  }
  return target;
}

function walkFolder(dir: string, rel: string, files: Map<string, Uint8Array>): void {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (IGNORED.has(entry.name)) {
      continue;
    }
    const path = rel === '' ? entry.name : `${rel}/${entry.name}`;
    const full = join(dir, entry.name);
    const stat = lstatSync(full);
    if (stat.isSymbolicLink()) {
      throw new Stopped(
        `The folder holds a symbolic link at ${path}. This tool does not follow links. Use plain files and folders.`,
      );
    }
    if (stat.isDirectory()) {
      walkFolder(full, path, files);
    } else if (stat.isFile()) {
      files.set(path, new Uint8Array(readFileSync(full)));
    } else {
      throw new Stopped(`The folder holds something that is not a file or folder at ${path}.`);
    }
  }
}

function readFolder(folderArg: string): Files {
  const folder = resolve(folderArg);
  let stat;
  try {
    stat = lstatSync(folder);
  } catch {
    throw new Stopped(`The folder ${folderArg} does not exist. Check the path after --folder.`);
  }
  if (stat.isSymbolicLink()) {
    throw new Stopped(`The folder ${folderArg} is a symbolic link. Give a plain folder.`);
  }
  if (!stat.isDirectory()) {
    throw new Stopped(`The path ${folderArg} is not a folder.`);
  }
  const files = new Map<string, Uint8Array>();
  walkFolder(folder, '', files);
  return files;
}

function ensureParent(root: string, path: string): void {
  let current = root;
  let rel = '';
  for (const part of path.split('/').slice(0, -1)) {
    rel = rel === '' ? part : `${rel}/${part}`;
    current = join(current, part);
    if (!existsSync(current)) {
      mkdirSync(current);
      continue;
    }
    const stat = lstatSync(current);
    if (stat.isSymbolicLink()) {
      throw new Stopped(
        `The folder holds a symbolic link at ${rel}. This tool does not follow links. Use plain files and folders.`,
      );
    }
    if (!stat.isDirectory()) {
      throw new Stopped(`The path ${rel} in the folder is not a folder.`);
    }
  }
}

function removeGone(dir: string, rel: string, keep: ReadonlySet<string>): void {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    if (IGNORED.has(entry.name)) {
      continue;
    }
    const path = rel === '' ? entry.name : `${rel}/${entry.name}`;
    const full = join(dir, entry.name);
    const stat = lstatSync(full);
    if (stat.isSymbolicLink()) {
      throw new Stopped(
        `The folder holds a symbolic link at ${path}. This tool does not follow links. Use plain files and folders.`,
      );
    }
    if (stat.isDirectory()) {
      removeGone(full, path, keep);
      if (readdirSync(full).length === 0) {
        rmdirSync(full);
      }
    } else if (!keep.has(path)) {
      unlinkSync(full);
    }
  }
}

function writeFolder(folderArg: string, files: Files): void {
  const folder = resolve(folderArg);
  if (existsSync(folder)) {
    const stat = lstatSync(folder);
    if (stat.isSymbolicLink()) {
      throw new Stopped(`The folder ${folderArg} is a symbolic link. Give a plain folder.`);
    }
    if (!stat.isDirectory()) {
      throw new Stopped(`The path ${folderArg} is not a folder.`);
    }
  } else {
    mkdirSync(folder, { recursive: true });
  }
  const targets = new Map<string, Uint8Array>();
  for (const [path, bytes] of files) {
    if (!isIgnored(path)) {
      checkedPath(folder, path);
      targets.set(path, bytes);
    }
  }
  removeGone(folder, '', new Set(targets.keys()));
  for (const [path, bytes] of targets) {
    const target = checkedPath(folder, path);
    ensureParent(folder, path);
    if (existsSync(target)) {
      const stat = lstatSync(target);
      if (stat.isSymbolicLink()) {
        throw new Stopped(
          `The folder holds a symbolic link at ${path}. This tool does not follow links. Use plain files and folders.`,
        );
      }
      if (!stat.isFile()) {
        throw new Stopped(`The path ${path} in the folder is not a file.`);
      }
    }
    writeFileSync(target, bytes);
  }
}

function writeBytes(path: string, bytes: Uint8Array): void {
  try {
    mkdirSync(dirname(resolve(path)), { recursive: true });
    writeFileSync(path, bytes);
  } catch {
    throw new Stopped(`Could not write ${path}. Check that you may write there.`);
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
  leads_somewhere: leadsSomewhere,
  download: downloadFile,
  knows_hybrid: () => knowsHybrid(),
  key_exchange: async (address) => await keyExchangeOf(address),
  read: readBytes,
  write: writeBytes,
  read_folder: readFolder,
  write_folder: writeFolder,
  unpacked,
  random: (bytes: number) => new Uint8Array(randomBytes(bytes)),
  // eslint-disable-next-line no-restricted-syntax -- The one place where the clock is read
  now: () => Date.now(),
  wait: waitFor,
  read_line: readLine,
  say: (line: string) => {
    process.stdout.write(`${line}\n`);
  },
};
