import { BrokenRelease } from './broken.ts';

/** Files in a package, from path to bytes. */
export type Files = ReadonlyMap<string, Uint8Array>;

const BLOCK = 512;
const ZERO_BLOCK = new Uint8Array(BLOCK);
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
const NAME_FIELD = 100;
const PREFIX_FIELD = 155;
const SAFE = /^[A-Za-z0-9._/@$+-]+$/;

/** True when a path may be in a package: plain characters, no empty or parent part. */
export function isSafePath(path: string): boolean {
  if (path === '' || !SAFE.test(path) || path.startsWith('/') || path.endsWith('/')) {
    return false;
  }
  return path.split('/').every((part) => part !== '' && part !== '.' && part !== '..');
}

function comparePaths(a: string, b: string): number {
  if (a < b) {
    return -1;
  }
  return a > b ? 1 : 0;
}

function writeOctal(header: Uint8Array, offset: number, length: number, value: number): void {
  const digits = value.toString(8);
  if (digits.length > length - 1) {
    throw new BrokenRelease('A value in the package is too large for the tar format.');
  }
  const text = `${'0'.repeat(length - 1 - digits.length)}${digits}\0`;
  header.set(encoder.encode(text), offset);
}

function writeChecksum(header: Uint8Array): void {
  for (let at = 148; at < 156; at += 1) {
    header[at] = 0x20;
  }
  let sum = 0;
  for (const byte of header) {
    sum += byte;
  }
  const text = `${sum.toString(8).padStart(6, '0')}\0 `;
  header.set(encoder.encode(text), 148);
}

function splitPath(path: string): { readonly name: string; readonly prefix: string } {
  if (encoder.encode(path).length <= NAME_FIELD) {
    return { name: path, prefix: '' };
  }
  for (let at = path.lastIndexOf('/'); at > 0; at = path.lastIndexOf('/', at - 1)) {
    const prefix = path.slice(0, at);
    const name = path.slice(at + 1);
    const fits = name !== '' && encoder.encode(name).length <= NAME_FIELD;
    if (fits && encoder.encode(prefix).length <= PREFIX_FIELD) {
      return { name, prefix };
    }
  }
  throw new BrokenRelease(`The file path does not fit in a tar header: ${path}`);
}

function entryBlocks(path: string, data: Uint8Array): readonly Uint8Array[] {
  const header = new Uint8Array(BLOCK);
  const { name, prefix } = splitPath(path);
  header.set(encoder.encode(name), 0);
  writeOctal(header, 100, 8, 0o644);
  writeOctal(header, 108, 8, 0);
  writeOctal(header, 116, 8, 0);
  writeOctal(header, 124, 12, data.length);
  writeOctal(header, 136, 12, 0);
  header[156] = 0x30;
  header.set(encoder.encode('ustar\0'), 257);
  header.set(encoder.encode('00'), 263);
  header.set(encoder.encode(prefix), 345);
  writeChecksum(header);
  const padding = (BLOCK - (data.length % BLOCK)) % BLOCK;
  const blocks = [header, data];
  if (padding > 0) {
    blocks.push(new Uint8Array(padding));
  }
  return blocks;
}

function joinBlocks(blocks: readonly Uint8Array[]): Uint8Array {
  const size = blocks.reduce((sum, block) => sum + block.length, 0);
  const out = new Uint8Array(size);
  let at = 0;
  for (const block of blocks) {
    out.set(block, at);
    at += block.length;
  }
  return out;
}

/** Makes a ustar archive with the same bytes on every computer. */
export function writeTar(files: Files): Uint8Array {
  const entries = [...files.entries()].sort(([a], [b]) => comparePaths(a, b));
  const blocks: Uint8Array[] = [];
  for (const [path, data] of entries) {
    blocks.push(...entryBlocks(path, data));
  }
  blocks.push(ZERO_BLOCK, ZERO_BLOCK);
  return joinBlocks(blocks);
}

function blockAt(bytes: Uint8Array, offset: number, message: string): Uint8Array {
  if (offset + BLOCK > bytes.length) {
    throw new BrokenRelease(message);
  }
  return bytes.subarray(offset, offset + BLOCK);
}

function isZero(block: Uint8Array): boolean {
  for (const byte of block) {
    if (byte !== 0) {
      return false;
    }
  }
  return true;
}

function parseOctal(header: Uint8Array, offset: number, length: number, what: string): number {
  let text = '';
  for (const byte of header.subarray(offset, offset + length)) {
    text += String.fromCharCode(byte);
  }
  text = text.replace(/[ \0]+$/u, '');
  if (!/^[0-7]+$/u.test(text)) {
    throw new BrokenRelease(`A file header has a bad ${what} field.`);
  }
  const value = Number.parseInt(text, 8);
  if (!Number.isSafeInteger(value)) {
    throw new BrokenRelease(`A file header has a bad ${what} field.`);
  }
  return value;
}

function checksum(header: Uint8Array): number {
  let sum = 0;
  for (let at = 0; at < BLOCK; at += 1) {
    const byte = header[at] ?? 0;
    sum += at >= 148 && at < 156 ? 0x20 : byte;
  }
  return sum;
}

function hasText(header: Uint8Array, offset: number, text: string): boolean {
  const wanted = encoder.encode(text);
  return wanted.every((byte, index) => header[offset + index] === byte);
}

function checkHeader(header: Uint8Array): void {
  if (parseOctal(header, 148, 8, 'checksum') !== checksum(header)) {
    throw new BrokenRelease('A file header has a bad checksum. The package is damaged.');
  }
  if (!hasText(header, 257, 'ustar\0')) {
    throw new BrokenRelease('The package is not in the ustar format.');
  }
  const type = header[156] ?? 0;
  if (type !== 0x30 && type !== 0) {
    throw new BrokenRelease('The package holds something that is not a regular file.');
  }
}

function fieldText(header: Uint8Array, offset: number, length: number): string {
  const field = header.subarray(offset, offset + length);
  let end = 0;
  while (end < field.length && field[end] !== 0) {
    end += 1;
  }
  try {
    return decoder.decode(field.subarray(0, end));
  } catch {
    throw new BrokenRelease('The package has a file name that is not valid text.');
  }
}

function pathOf(header: Uint8Array): string {
  const name = fieldText(header, 0, NAME_FIELD);
  const prefix = fieldText(header, 345, PREFIX_FIELD);
  return prefix === '' ? name : `${prefix}/${name}`;
}

function dataOf(
  bytes: Uint8Array,
  header: Uint8Array,
  offset: number,
): { readonly data: Uint8Array; readonly next: number } {
  const size = parseOctal(header, 124, 12, 'size');
  const start = offset + BLOCK;
  const end = start + size;
  const next = start + Math.ceil(size / BLOCK) * BLOCK;
  if (end > bytes.length || next > bytes.length) {
    throw new BrokenRelease('The package ends inside a file.');
  }
  return { data: bytes.slice(start, end), next };
}

interface ReadState {
  readonly files: Map<string, Uint8Array>;
  readonly seen: Set<string>;
}

function readEntry(
  bytes: Uint8Array,
  offset: number,
  header: Uint8Array,
  state: ReadState,
): number {
  checkHeader(header);
  const path = pathOf(header);
  if (!isSafePath(path)) {
    throw new BrokenRelease(`The package has an unsafe file path: ${path}`);
  }
  const lower = path.toLowerCase();
  if (state.seen.has(lower)) {
    throw new BrokenRelease(`The package lists ${path} twice.`);
  }
  state.seen.add(lower);
  const { data, next } = dataOf(bytes, header, offset);
  state.files.set(path, data);
  return next;
}

function checkEnd(bytes: Uint8Array, offset: number): void {
  const second = blockAt(bytes, offset + BLOCK, 'The package ends before its end marker.');
  if (!isZero(second)) {
    throw new BrokenRelease('The package does not end with two empty blocks.');
  }
  for (let at = offset + 2 * BLOCK; at < bytes.length; at += 1) {
    if (bytes[at] !== 0) {
      throw new BrokenRelease('The package has data after its end marker.');
    }
  }
}

/** Reads a ustar archive without writing anything to disk first. */
export function readTar(bytes: Uint8Array): Files {
  const state: ReadState = { files: new Map(), seen: new Set() };
  let offset = 0;
  let block = blockAt(bytes, offset, 'The package ends before its end marker.');
  while (!isZero(block)) {
    offset = readEntry(bytes, offset, block, state);
    block = blockAt(bytes, offset, 'The package ends before its end marker.');
  }
  checkEnd(bytes, offset);
  return state.files;
}
