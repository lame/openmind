import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { realWorld } from './real.ts';
import { Stopped } from './stopped.ts';

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);

function decode(bytes: Uint8Array | undefined): string {
  if (bytes === undefined) {
    throw new Error('The test file is missing.');
  }
  return new TextDecoder().decode(bytes);
}

describe('real folders', () => {
  it('reads and writes files, ignores .git and node_modules, and removes files that are gone', () => {
    const folder = mkdtempSync(join(tmpdir(), 'openmind-folder-'));
    try {
      mkdirSync(join(folder, '.git'));
      writeFileSync(join(folder, '.git/config'), 'git');
      mkdirSync(join(folder, 'node_modules/pkg'), { recursive: true });
      writeFileSync(join(folder, 'node_modules/pkg/index.js'), 'pkg');
      writeFileSync(join(folder, 'keep.txt'), 'one');
      writeFileSync(join(folder, 'gone.txt'), 'gone');
      expect([...realWorld.read_folder(folder).keys()].sort()).toEqual(['gone.txt', 'keep.txt']);

      realWorld.write_folder(
        folder,
        new Map([
          ['keep.txt', encode('two')],
          ['new/dir/file.txt', encode('new')],
        ]),
      );
      const files = realWorld.read_folder(folder);
      expect([...files.keys()].sort()).toEqual(['keep.txt', 'new/dir/file.txt']);
      expect(decode(files.get('keep.txt'))).toBe('two');
      expect(decode(files.get('new/dir/file.txt'))).toBe('new');
      expect(existsSync(join(folder, 'gone.txt'))).toBe(false);
      expect(readFileSync(join(folder, '.git/config'), 'utf8')).toBe('git');
      expect(readFileSync(join(folder, 'node_modules/pkg/index.js'), 'utf8')).toBe('pkg');
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  });

  it('refuses symbolic links and paths that leave the folder', () => {
    const root = mkdtempSync(join(tmpdir(), 'openmind-folder-'));
    const folder = join(root, 'repo');
    const outside = join(root, 'outside.txt');
    try {
      mkdirSync(folder);
      writeFileSync(outside, 'outside');
      symlinkSync(outside, join(folder, 'link.txt'));
      expect(() => {
        realWorld.read_folder(folder);
      }).toThrow(Stopped);
      expect(() => {
        realWorld.write_folder(folder, new Map([['safe.txt', encode('x')]]));
      }).toThrow(Stopped);
      expect(readFileSync(outside, 'utf8')).toBe('outside');

      const other = join(root, 'plain');
      mkdirSync(other);
      symlinkSync(other, join(root, 'linked'));
      expect(() => {
        realWorld.read_folder(join(root, 'linked'));
      }).toThrow(Stopped);
      expect(() => {
        realWorld.write_folder(join(root, 'linked'), new Map());
      }).toThrow(Stopped);

      expect(() => {
        realWorld.write_folder(other, new Map([['../outside.txt', encode('bad')]]));
      }).toThrow(Stopped);
      expect(readFileSync(outside, 'utf8')).toBe('outside');
      expect(existsSync(join(root, 'outside.txt'))).toBe(true);
    } finally {
      rmSync(root, { recursive: true, force: true });
    }
  });
});
