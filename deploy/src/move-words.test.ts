import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { moveSentence } from './move-words.ts';

function rustFile(): string {
  return readFileSync(join(import.meta.dirname, '../../crates/core/src/moving/fault.rs'), 'utf8');
}

function functionText(source: string, name: string): string {
  const start = source.indexOf(`pub fn ${name}`);
  const rest = source.slice(start);
  const next = rest.indexOf('\n    }');
  return rest.slice(0, next);
}

function pairs(text: string, pattern: RegExp): ReadonlyMap<string, string> {
  const found = new Map<string, string>();
  for (const match of text.matchAll(pattern)) {
    const name = match[1];
    const value = match[2];
    if (name !== undefined && value !== undefined) {
      found.set(name, value);
    }
  }
  return found;
}

describe('move words', () => {
  it('has the same words and sentences as the old side reports', () => {
    const source = rustFile();
    const words = pairs(functionText(source, 'as_str'), /Self::(\w+)\s*=>\s*"([^"]+)"/gu);
    const sentences = pairs(
      functionText(source, 'sentence'),
      /Self::(\w+)\s*=>\s*\{?\s*"([^"]+)"/gu,
    );
    expect(words.size).toBe(20);
    expect(sentences.size).toBe(20);
    for (const [name, word] of words) {
      expect(moveSentence(word), word).toBe(sentences.get(name));
    }
  });

  it('knows no sentence for a word that is not a fault', () => {
    expect(moveSentence('something_new')).toBeNull();
  });

  it('says why forget waits while let-go is owed', () => {
    expect(moveSentence('let_go_owed')).toContain('not heard yet');
    expect(moveSentence('let_go_owed')).toContain('after the hour');
  });
});
