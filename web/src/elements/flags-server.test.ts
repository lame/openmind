import { expect, it } from 'vitest';
import { heading, setting } from '../testing/harbour-flags.ts';
import { openFlagRules } from './flags-server.ts';
import type { Rules } from './rules-kept.ts';

const NOON = 1_800_000_000_000;
const half = {
  type: 'split',
  by: { kind: 'visitor', attribute: null },
  shares: [
    { variation: 'old', share_bps: 5000 },
    { variation: 'new', share_bps: 5000 },
  ],
} as const;
const rules: Rules = {
  draw_key: 'A'.repeat(86),
  segments: {},
  asks: ['for-members'],
  flags: {
    'new-heading': {
      setting: { ...setting, otherwise: half },
      values: Object.fromEntries(heading.variations.map(({ key, value }) => [key, value])),
      tests: [{ flag_test_id: 'fts_1', rule: null }],
    },
  },
};

/** The website's server, and what it asks the instance. */
function server(first: (path: string) => Response | Promise<Response>) {
  const state = { answer: first, now: NOON };
  const sent: { path: string; query: URLSearchParams; heads: Headers }[] = [];
  const timers = new Map<symbol, { readonly due: number; readonly call: () => void }>();
  const warned: string[] = [];
  let ids = 0;
  const all = openFlagRules(
    { instance: 'https://book.example.com', site: 'https://www.example.com', key: 'made-up' },
    {
      send: (address, request) => {
        const { pathname, searchParams } = new URL(address instanceof Request ? '' : address);
        const path = pathname.slice('/api/v1/flags/'.length);
        sent.push({ path, query: searchParams, heads: new Headers(request?.headers) });
        return Promise.resolve(path).then((one) => state.answer(one));
      },
      now: () => state.now,
      makeId: () => `id-${(ids += 1)}`,
      after: (milliseconds, call) => {
        const id = Symbol('timer');
        timers.set(id, { due: state.now + milliseconds, call });
        return () => timers.delete(id);
      },
      warn: (text) => {
        warned.push(text);
      },
    },
  );
  /** Time goes by. */
  const pass = async (milliseconds: number) => {
    await settled();
    state.now += milliseconds;
    for (const [id, { due, call }] of timers) {
      if (due <= state.now) {
        timers.delete(id);
        call();
      }
    }
    await settled();
  };
  const give = async (visitor: string) => {
    const given = all.for({ flags, visitor, network });
    await given.ready;
    return given.value('new-heading', 'what the page has');
  };
  const paths = () => sent.map(({ path }) => path);
  return { state, all, sent, warned, pass, give, paths };
}

const flags = ['new-heading'];
const network = '192.0.2.7';
const settled = () => new Promise((resolve) => setTimeout(resolve));
const never = () => new Promise<never>(() => undefined);

it('decides for many visitors with one question, the same each time', async () => {
  const site = server(() => Response.json(rules));
  const visitors = Array.from({ length: 40 }, (_, number) => `v-${number}`);
  const first = await Promise.all(visitors.map(site.give));
  expect(new Set(first)).toEqual(new Set(['Move', 'Breathe']));
  expect(await Promise.all(visitors.map(site.give))).toEqual(first);
  expect(site.paths()).toEqual(['rules']);
  expect(site.sent[0]?.heads.get('Openmind-Site-Key')).toBe('made-up');
  expect(site.sent[0]?.heads.get('Origin')).toBe('https://www.example.com');
  expect(site.warned).toEqual([]);
});

it('says what was seen, for the test that counts them', async () => {
  const site = server((path) => Response.json(path === 'rules' ? rules : {}));
  const later: Promise<unknown>[] = [];
  const keep = (work: Promise<unknown>) => void later.push(work);
  const given = site.all.for({ flags, visitor: 'v-1', network, later: keep });
  await given.ready;
  given.shown('new-heading');
  given.track('trial-form-sent');
  given.close();
  await settled();
  expect(site.paths().toSorted()).toEqual(['rules', 'seen', 'shown', 'track']);
  expect(site.sent.at(-1)?.heads.get('Openmind-Visitor')).toBe(network);
  expect(later).toHaveLength(4);
});

it('asks only for what the instance alone can decide, and never for what is not there', async () => {
  const flag = { variation: 'gold', value: 'Welcome back' };
  const site = server((path) =>
    Response.json(path === 'rules' ? rules : { flags: { 'for-members': flag } }),
  );
  const asker = { visitor: 'v-1', network, token: () => 'session' };
  const all = ['new-heading', 'for-members', 'misspelt', 'constructor'];
  const given = site.all.for({ ...asker, flags: all });
  await given.ready;
  expect(given.value('for-members', '')).toBe('Welcome back');
  expect(given.value('new-heading', '')).not.toBe('');
  expect(given.variation('misspelt')).toBeUndefined();
  expect(site.paths()).toEqual(['rules', 'evaluate']);
  expect(site.sent.at(-1)?.query.get('flags')).toBe('for-members');
  expect(site.sent.at(-1)?.heads.get('Authorization')).toBe('Bearer session');
  await site.all.for({ ...asker, flags: ['misspelt'] }).ready;
  expect(site.paths()).toHaveLength(2);

  // Without an answer, or with one that takes long, the others are still decided.
  for (const answer of [() => Promise.reject(new TypeError('lost')), never]) {
    site.state.answer = answer;
    const again = site.all.for({ ...asker, flags: all });
    await site.pass(600);
    await again.ready;
    expect(again.value('new-heading', '')).not.toBe('');
    expect(again.variation('for-members')).toBeUndefined();
  }
});

it.each([
  ['refuses', () => Response.json({ code: 'unavailable' }, { status: 503 }), '503 unavailable'],
  ['is not there', () => Promise.reject(new TypeError('lost')), 'no answer'],
  ['gives something else', () => Response.json({}), 'an answer that is none'],
])('keeps its rules when the instance %s, and gives it a rest', async (_, answer, why) => {
  const site = server(() => Response.json(rules));
  const first = await site.give('v-1');
  site.state.answer = answer;
  await site.pass(29_000);
  expect(await site.give('v-1')).toBe(first);
  expect(site.paths()).toHaveLength(1);
  await site.pass(1_000);
  for (let visitor = 0; visitor < 20; visitor += 1) {
    expect(await site.give('v-1')).toBe(first);
    await settled();
  }
  expect(site.paths()).toHaveLength(2);
  await site.pass(600_000);
  expect(await site.give('v-1')).toBe(first);
  expect(site.paths()).toHaveLength(3);
  expect(site.warned).toHaveLength(1);
  expect(site.warned[0]).toContain(why);
});

it('decides with old rules while the instance hangs, and one short wait is enough', async () => {
  const site = server(() => Response.json(rules));
  const first = await site.give('v-1');
  site.state.answer = never;
  await site.pass(360_000);
  const waits = site.give('v-1');
  await site.pass(599);
  const isStill = await Promise.race([waits.then(() => false), settled().then(() => true)]);
  expect(isStill).toBe(true);
  await site.pass(1);
  expect(await waits).toBe(first);
  // Nobody after them waits, and no time has to pass for that.
  expect(await site.give('v-1')).toBe(first);
  expect(site.paths()).toEqual(['rules', 'rules']);
});

it('waits for new rules after a long pause, so that what was turned off is off', async () => {
  const site = server(() => Response.json(rules));
  await site.give('v-1');
  const heads = rules.flags['new-heading'];
  const off = { ...heads, setting: { ...setting, is_on: false } };
  site.state.answer = () => Response.json({ ...rules, flags: { 'new-heading': off } });
  await site.pass(60_000);
  const given = site.all.for({ flags, visitor: 'v-1', network });
  await given.ready;
  expect(given.variation('new-heading')).toBe(setting.off);
});

it('asks once for all who come first, and again if that question got lost', async () => {
  const site = server(never);
  const lost = [site.give('v-1'), site.give('v-2')];
  await site.pass(600);
  expect(await Promise.all(lost)).toEqual(['what the page has', 'what the page has']);
  expect(site.paths()).toEqual(['rules']);
  site.state.answer = () => Response.json(rules);
  await site.pass(4_401);
  expect(await Promise.all(['v-3', 'v-4'].map(site.give))).not.toContain('what the page has');
  expect(site.paths()).toEqual(['rules', 'rules']);
});

it('gives nothing to someone whom the instance would refuse', async () => {
  const site = server(() => Response.json(rules));
  const odd = [
    { visitor: '' },
    { visitor: 'é'.repeat(33) },
    { who: { visitor: { note: 'x'.repeat(4_000) } } },
    { who: { visitor: { key: 7 } } },
  ];
  for (const one of odd) {
    const given = site.all.for({ flags, network, ...one });
    await given.ready;
    expect(given.variation('new-heading'), JSON.stringify(one).slice(0, 40)).toBeUndefined();
  }
});
