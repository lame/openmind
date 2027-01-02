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

it('gives the camera to our own pages, but not where a card is filled in', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  const cameras = [...rules].flatMap(([address, own]) =>
    policy(own).flatMap((one) =>
      (one.match(/camera=\([^)]*\)/g) ?? []).map((who) => `${address} ${who}`),
    ),
  );
  expect(cameras).toEqual(['/* camera=(self)', '/pay/* camera=()', '/live camera=(self)']);
});

it('gives the microphone to the live page alone', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  const open = [...rules].filter(([, own]) =>
    policy(own).some((one) => /microphone=\((?!\))/.test(one)),
  );
  expect(open.map(([address]) => address)).toEqual(['/live']);
  const own = rules.get('/live') ?? [];
  // Someone's own link is in its address, and it loads nothing that others could change.
  expect(own).toContain('Referrer-Policy: no-referrer');
  const content = own.find((one) => one.startsWith('Content-Security-Policy')) ?? '';
  expect(content).toContain("script-src 'self' 'wasm-unsafe-eval';");
  expect(
    content
      .match(/(?:https|wss):[^\s;]+/g)
      ?.every((one) => one.endsWith('//*.realtime.cloudflare.com')),
  ).toBe(true);
});

it('takes away each header before it gives another one in its place', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  const names = (own: readonly string[]) =>
    own.filter((one) => !one.startsWith('!')).map((one) => one.split(':')[0] ?? '');
  const everywhere = names(rules.get('/*') ?? []);
  for (const [address, own] of [...rules].filter(([one]) => one !== '/*')) {
    for (const name of names(own).filter((one) => everywhere.includes(one))) {
      expect(own, address).toContain(`! ${name}`);
    }
  }
});

it('plays and sends videos on their own pages, and only at the service that keeps them', () => {
  const rules = read(readFileSync(FILE, 'utf8'));
  expect(rules.get('/videos')).toEqual(rules.get('/videos/*'));
  expect(rules.get('/videos')?.join()).toContain(
    'frame-src https://*.cloudflarestream.com https://*.videodelivery.net;',
  );
  expect(rules.get('/*')?.join()).not.toContain('cloudflarestream');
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
