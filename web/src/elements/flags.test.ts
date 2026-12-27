import { expect, it } from 'vitest';
import { type Around, type Asking, type Flags, openFlags } from './flags.ts';

const HOUR = 3_600_000;
const NOON = 1_800_000_000_000;
const given = (value: unknown, flag_test_id?: string) => ({
  flags: {
    heading: { variation: 'new', value, ...(flag_test_id !== undefined && { flag_test_id }) },
  },
});
const answer = (body: unknown, status = 200) => Promise.resolve(Response.json(body, { status }));

interface Sent {
  readonly url: URL;
  readonly body: unknown;
  readonly heads: Headers;
}

/** A page whose clock and server do what the test says. */
function page(first: (sent: Sent) => Promise<Response>) {
  const sent: Sent[] = [];
  const timers = new Map<() => void, number>();
  const leaves = new Set<() => void>();
  const state = { answer: first, now: NOON, kept: '', ids: 0 };
  const around: Around = {
    origin: 'https://book.example.com',
    send: (address, request) => {
      const body: unknown = typeof request?.body === 'string' ? JSON.parse(request.body) : null;
      const url = new URL(typeof address === 'string' ? address : '');
      const one = { url, body, heads: new Headers(request?.headers) };
      sent.push(one);
      return state.answer(one);
    },
    kept: {
      take: () => state.kept || null,
      put: (text) => {
        state.kept = text;
      },
    },
    now: () => state.now,
    makeId: () => {
      state.ids += 1;
      return `id-${state.ids}`;
    },
    after: (milliseconds, call) => {
      timers.set(call, milliseconds);
      return () => timers.delete(call);
    },
    onLeave: (call) => {
      leaves.add(call);
      return () => leaves.delete(call);
    },
  };
  return {
    state,
    sent,
    timers,
    open: (asking: Partial<Asking> = {}): Flags =>
      openFlags({ flags: ['heading'], visitor: 'v1', ...asking }, around),
    /** Everything that waits for this long. */
    passes: (milliseconds: number) => {
      for (const [call, wait] of [...timers]) {
        if (wait === milliseconds) {
          call();
        }
      }
    },
    leave: () => {
      for (const call of leaves) {
        call();
      }
    },
    told: (what: string) =>
      sent.filter(({ url }) => url.pathname === `/api/v1/flags/${what}`).map(({ body }) => body),
  };
}

const settled = () => new Promise((resolve) => setTimeout(resolve));

it('asks for its flags and gives what they say', async () => {
  const site = page(() => answer(given('Breathe')));
  const flags = site.open({ who: { visitor: { country: 'US' } }, environment: 'test' });
  expect(flags.value('heading', 'Move')).toBe('Move');
  await flags.ready;
  expect(flags.value('heading', 'Move')).toBe('Breathe');
  expect(flags.variation('heading')).toBe('new');
  expect(flags.value('other', 3)).toBe(3);
  expect(Object.fromEntries(site.sent[0]?.url.searchParams ?? [])).toEqual({
    flags: 'heading',
    visitor: 'v1',
    who: '{"visitor":{"country":"US"}}',
    environment: 'test',
  });
  expect(site.sent[0]?.heads.has('Authorization')).toBe(false);
});

it.each([
  ['a broken answer', () => answer({ flags: { heading: 'Breathe' } })],
  ['a refusal', () => answer(given('Breathe'), 429)],
  ['no connection', () => Promise.reject(new TypeError('lost'))],
  ['a value of another kind', () => answer(given(['Breathe']))],
])('uses what the page has after %s', async (_, first) => {
  const flags = page(first).open();
  await flags.ready;
  expect(flags.value('heading', 'Move')).toBe('Move');
});

it('lets the page wait only so long, and takes a late answer all the same', async () => {
  let arrive: (response: Response) => void = () => undefined;
  const site = page(
    () =>
      new Promise((resolve) => {
        arrive = resolve;
      }),
  );
  const flags = site.open({ wait: 200 });
  let changes = 0;
  flags.onChange(() => {
    changes += 1;
  });
  site.passes(200);
  await flags.ready;
  expect(flags.value('heading', 'Move')).toBe('Move');
  arrive(Response.json(given('Breathe')));
  await settled();
  expect([flags.value('heading', 'Move'), changes]).toEqual(['Breathe', 1]);
});

it('shows the next page at once what this one got, and then asks again', async () => {
  const site = page(() => answer(given('Breathe')));
  await site.open().ready;
  site.state.answer = () => answer(given('Rest'));
  const next = site.open();
  expect(next.value('heading', 'Move')).toBe('Breathe');
  await next.ready;
  await settled();
  expect(next.value('heading', 'Move')).toBe('Rest');
  // Not for someone else, nor a day later, nor what nobody can read.
  expect(site.open({ visitor: 'v2' }).value('heading', 'Move')).toBe('Move');
  await settled();
  await site.open().ready;
  site.state.now += 25 * HOUR;
  expect(site.open().value('heading', 'Move')).toBe('Move');
  site.state.kept = '{';
  expect(site.open().value('heading', 'Move')).toBe('Move');
});

it('keeps nothing for someone without an id', async () => {
  const site = page(() => answer(given('Breathe')));
  await site.open({ visitor: undefined }).ready;
  expect(site.state.kept).toBe('');
  expect(site.sent[0]?.url.searchParams.has('visitor')).toBe(false);
});

it('says once what was seen, before what the visitor did then', async () => {
  const site = page(() => answer(given('Breathe', 'fte_1')));
  const flags = site.open({ who: { visitor: { country: 'US' } }, token: () => 'made-up' });
  flags.shown('heading');
  await flags.ready;
  let arrive: (response: Response) => void = () => undefined;
  site.state.answer = () =>
    new Promise((resolve) => {
      arrive = resolve;
    });
  flags.shown('heading');
  flags.shown('heading');
  flags.track('trial-form-sent', 1200);
  await settled();
  const who = { visitor: { country: 'US' } };
  expect(site.told('seen')).toEqual([
    { flag_test_id: 'fte_1', variation: 'new', visitor: 'v1', who },
  ]);
  expect(site.told('track')).toEqual([]);
  site.state.answer = () => answer({});
  arrive(Response.json({}));
  await settled();
  expect(site.told('track')).toEqual([
    { event_id: 'id-2', event: 'trial-form-sent', amount: 1200, visitor: 'v1' },
  ]);
  expect(site.sent.at(-1)?.heads.get('Authorization')).toBe('Bearer made-up');
  site.leave();
  site.leave();
  expect(site.told('shown')).toEqual([{ environment: 'live', shown: { heading: { new: 2 } } }]);
});

it('says an event again under the same id when the connection was lost', async () => {
  const site = page(() => answer(given('Breathe')));
  const flags = site.open();
  await flags.ready;
  site.state.answer = () => Promise.reject(new TypeError('lost'));
  flags.track('trial-form-sent');
  await settled();
  const [first, again] = site.told('track');
  expect(first).toEqual(again);
  const keys = site.sent.slice(-2).map(({ heads }) => heads.get('Idempotency-Key'));
  expect(new Set(keys).size).toBe(1);
});

it('asks again every few minutes, and when someone signs in, until it is closed', async () => {
  const site = page(() => answer(given('Breathe')));
  const flags = site.open({ every: 5 });
  await flags.ready;
  site.state.answer = () => answer(given('Rest'));
  site.passes(30_000);
  await settled();
  expect(flags.value('heading', 'Move')).toBe('Rest');
  site.state.answer = ({ url }) => answer(given(url.searchParams.get('visitor')));
  await flags.change({ visitor: 'v2' });
  expect(flags.value('heading', 'Move')).toBe('v2');
  flags.close();
  expect(site.timers.size).toBe(0);
});

it('does not take a slow answer about whom it asked for before', async () => {
  const waits: ((response: Response) => void)[] = [];
  const site = page(() => new Promise((resolve) => waits.push(resolve)));
  const flags = site.open();
  const changed = flags.change({ visitor: 'v2' });
  waits[1]?.(Response.json(given('second')));
  await changed;
  waits[0]?.(Response.json(given('first')));
  await settled();
  expect(flags.value('heading', '')).toBe('second');
});
