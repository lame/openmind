import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

it('shows the example of the kit for websites in its README as it was tested', () => {
  const example = readFileSync('packages/sdk/example/class.js', 'utf8').trimEnd();
  expect(readFileSync('packages/sdk/README.md', 'utf8')).toContain(example);
});
