import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

const FILE = new URL('../../web/public/_headers', import.meta.url);

/** The headers under each address, with a `!` before one that is taken away first. */
function read(text: string): Map<string, string[]> {
  const rules = new Map<string, string[]>();
  let own: string[] = [];
  for (const line of text.split('\n').filter((one) => one !== '' && !one.startsWith('#'))) {
    if (line.startsWith(' ')) {
      own.push(line.trim());
    } else {
      own = [];
      rules.set(line, own);
    }
  }
  return rules;
}

const policy = (rules: string[] | undefined) =>
  rules?.filter((one) => one.includes('Permissions-Policy')) ?? [];

it('lets only the pages where a card is filled in ask for a payment', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  expect(policy(rules.get('/*'))).toEqual([expect.stringMatching(/payment=\(\)$/)]);
  // Two rules for one header would be joined, and the stricter one would win.
  expect(policy(rules.get('/pay/*'))).toEqual([
    '! Permissions-Policy',
    expect.stringContaining('payment=(self "https://js.stripe.com"'),
  ]);
});

it('is reached only by a safe way', () => {
  const all = read(readFileSync(FILE, 'utf8')).get('/*') ?? [];
  expect(all).toContain('Strict-Transport-Security: max-age=2592000');
});

it('lets no text become a script, but where Stripe loads its own', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  const content = (address: string) =>
    rules.get(address)?.find((one) => one.startsWith('Content-Security-Policy'));
  expect(content('/*')).toContain("require-trusted-types-for 'script'");
  expect(content('/pay/*')).not.toContain('trusted-types');
});
