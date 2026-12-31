import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import { isFields, parseJson } from './json.ts';
import { WRANGLER_VERSION } from './wrangler-version.ts';

describe('WRANGLER_VERSION', () => {
  it('is the version that deploy/package.json pins', () => {
    const parsed = parseJson(readFileSync(new URL('../package.json', import.meta.url), 'utf8'));
    if (!isFields(parsed)) {
      throw new Error('deploy/package.json is not an object.');
    }
    const dependencies = parsed['dependencies'];
    if (!isFields(dependencies)) {
      throw new Error('deploy/package.json has no dependencies.');
    }
    expect(WRANGLER_VERSION).toBe(dependencies['wrangler']);
  });
});
