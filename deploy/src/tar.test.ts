import { describe, expect, it } from 'vitest';
import { BrokenRelease } from './broken.ts';
import { isSafePath, readTar, writeTar, type Files } from './tar.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

const filesOf = (entries: readonly (readonly [string, string])[]): Files =>
  new Map(entries.map(([path, text]) => [path, encode(text)]));

const contents = (files: Files): readonly (readonly [string, readonly number[]])[] =>
  [...files.entries()]
    .sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))
    .map(([path, bytes]): readonly [string, readonly number[]] => [path, [...bytes]]);

const flip = (bytes: Uint8Array, at: number): Uint8Array => {
  const copy = new Uint8Array(bytes);
  copy[at] = (copy[at] ?? 0) ^ 0xff;
  return copy;
};

const checksummed = (archive: Uint8Array): Uint8Array => {
  const copy = new Uint8Array(archive);
  copy.fill(0x20, 148, 156);
  let sum = 0;
  for (const byte of copy.subarray(0, 512)) {
    sum += byte;
  }
  copy.set(encode(`${sum.toString(8).padStart(6, '0')}\0 `), 148);
  return copy;
};

const withType = (archive: Uint8Array, type: string): Uint8Array => {
  const copy = new Uint8Array(archive);
  copy[156] = type.charCodeAt(0);
  return checksummed(copy);
};

const appending = (archive: Uint8Array, tail: readonly number[]): Uint8Array => {
  const out = new Uint8Array(archive.length + tail.length);
  out.set(archive);
  out.set(tail, archive.length);
  return out;
};

describe('tar', () => {
  it('writes and reads files back', () => {
    const input = filesOf([
      ['worker/index.js', 'one'],
      ['web/index.html', 'two'],
    ]);
    const archive = writeTar(input);
    expect(contents(readTar(archive))).toEqual(contents(input));
    expect([...readTar(archive).keys()]).toEqual(['web/index.html', 'worker/index.js']);
  });

  it('writes the same bytes whatever the order of the input', () => {
    const first = filesOf([
      ['worker/index.js', 'one'],
      ['web/index.html', 'two'],
    ]);
    const second = filesOf([
      ['web/index.html', 'two'],
      ['worker/index.js', 'one'],
    ]);
    expect(Buffer.from(writeTar(first)).equals(Buffer.from(writeTar(second)))).toBe(true);
  });

  it('sets the fixed header fields and ends with two zero blocks', () => {
    const archive = writeTar(filesOf([['worker/index.js', 'x']]));
    const header = archive.subarray(0, 512);
    const field = (offset: number, length: number): string =>
      new TextDecoder().decode(header.subarray(offset, offset + length));
    expect(field(100, 8)).toBe('0000644\0');
    expect(field(108, 8)).toBe('0000000\0');
    expect(field(116, 8)).toBe('0000000\0');
    expect(field(136, 12)).toBe('00000000000\0');
    expect(field(156, 1)).toBe('0');
    expect(field(257, 6)).toBe('ustar\0');
    expect(field(263, 2)).toBe('00');
    expect(header.subarray(265, 329).every((byte) => byte === 0)).toBe(true);
    expect(archive.length).toBe(512 + 512 + 1024);
    expect(archive.subarray(archive.length - 1024).every((byte) => byte === 0)).toBe(true);
  });

  it('splits a path of 101 to 200 bytes over the prefix field', () => {
    const paths = [
      `worker/${'a'.repeat(94)}`,
      `web/${'b'.repeat(80)}/${'c'.repeat(100)}`,
      `${'d'.repeat(150)}/${'e'.repeat(49)}`,
    ];
    for (const path of paths) {
      expect(path.length).toBeGreaterThan(100);
      expect(path.length).toBeLessThanOrEqual(200);
      const input = filesOf([[path, 'data']]);
      expect(contents(readTar(writeTar(input)))).toEqual(contents(input));
    }
    const split = writeTar(filesOf([[paths[0] ?? '', 'x']]));
    expect(new TextDecoder().decode(split.subarray(345, 351))).toBe('worker');
  });

  it('refuses a path that cannot be split for a header', () => {
    expect(() => writeTar(filesOf([['a'.repeat(101), 'x']]))).toThrow(BrokenRelease);
    expect(() => writeTar(filesOf([[`${'a'.repeat(50)}/${'b'.repeat(101)}`, 'x']]))).toThrow(
      BrokenRelease,
    );
    expect(() => writeTar(filesOf([[`${'a'.repeat(156)}/x`, 'x']]))).toThrow(BrokenRelease);
  });

  it('knows which paths are safe', () => {
    for (const path of ['worker/index.js', 'web/a@2x+b$1_v-2.3.js', 'a/b_c']) {
      expect(isSafePath(path), path).toBe(true);
    }
    for (const path of ['', '../x', '/x', 'a//b', 'a\\b', 'x/', './x', 'a/../b', 'a b', 'a:b']) {
      expect(isSafePath(path), path).toBe(false);
    }
  });

  it('refuses unsafe paths in an archive', () => {
    for (const path of ['../x', '/x', 'a//b', 'a\\b']) {
      expect(() => readTar(writeTar(filesOf([[path, 'x']]))), path).toThrow(BrokenRelease);
    }
  });

  it('refuses an entry that is not a regular file', () => {
    const archive = writeTar(filesOf([['worker/index.js', 'x']]));
    expect(() => readTar(withType(archive, '2'))).toThrow(BrokenRelease);
    expect(() => readTar(withType(archive, '5'))).toThrow(BrokenRelease);
  });

  it('refuses a path that comes twice in another case', () => {
    const input = filesOf([
      ['worker/a.js', 'one'],
      ['worker/A.js', 'two'],
    ]);
    expect(() => readTar(writeTar(input))).toThrow('twice');
  });

  it('refuses a bad checksum, magic or size', () => {
    const archive = writeTar(filesOf([['worker/index.js', 'x']]));
    expect(() => readTar(flip(archive, 0))).toThrow('checksum');
    expect(() => readTar(checksummed(flip(archive, 257)))).toThrow('ustar');
    const badSize = new Uint8Array(archive);
    badSize[124] = 'x'.charCodeAt(0);
    expect(() => readTar(checksummed(badSize))).toThrow('size');
  });

  it('refuses an archive that ends early', () => {
    const archive = writeTar(filesOf([['worker/index.js', 'some data here']]));
    expect(() => readTar(archive.slice(0, 100))).toThrow(BrokenRelease);
    expect(() => readTar(archive.slice(0, 600))).toThrow(BrokenRelease);
    expect(() => readTar(archive.slice(0, archive.length - 512))).toThrow(BrokenRelease);
  });

  it('accepts zeros after the end marker and refuses anything else', () => {
    const archive = writeTar(filesOf([['worker/index.js', 'x']]));
    expect(readTar(appending(archive, new Array<number>(512).fill(0))).size).toBe(1);
    expect(() => readTar(appending(archive, [1]))).toThrow('after its end marker');
  });
});
