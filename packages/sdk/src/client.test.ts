import { expect, it } from 'vitest';
import { openmind } from './client.ts';
import { careful } from './keep.ts';
import { type Heard, keep, madeUp, problem } from './testing.ts';

const AT = 'https://book.example.com';
const SESSION = '/api/v1/sites/session';
const NOON = Date.parse('2027-01-05T12:00:00Z');
const minutes = (count: number) => new Date(NOON + count * 60_000).toISOString();
const signedIn = (token: string, ends: number, renews = true, session = 'sss_1') => ({
  type: 'signed_in',
  token,
  site_session_id: session,
  ends_at: minutes(ends),
  renews,
  new_here: false,
});
const passes = { items: [] };
const isRefused = ({ token }: Heard, good: string) => token !== `Bearer ${good}`;

function visitor(answers: Parameters<typeof madeUp>[0], stores = { tab: keep(), browser: keep() }) {
  let time = NOON;
  let address = 'https://www.example.com/account?of=me#passes';
  const page = {
    address: () => address,
    become: (next: string) => {
      address = next;
    },
  };
  const { fetch, heard } = madeUp(answers);
  const studio = openmind(`${AT}/`, { fetch, now: () => time, page, ...stores });
  return {
    studio,
    heard,
    stores,
    page,
    waits: (count: number) => {
      time += count * 60_000;
    },
  };
}

it('asks for what anyone may see without a sign-in, and leaves out what is not said', async () => {
  const { studio, heard } = visitor({ '/api/v1/schedule': { items: [] } });
  const input = { from: '2027-01-05', to: '2027-01-12', studio_id: 'stu_1', service_id: null };
  await studio.read('/api/v1/schedule', input);
  expect(heard).toEqual([
    {
      path: '/api/v1/schedule?from=2027-01-05&to=2027-01-12&studio_id=stu_1',
      input: undefined,
      token: null,
      key: null,
      credentials: 'omit',
    },
  ]);
});

it('signs in with a code, keeps the token for the tab, and sends it along', async () => {
  const { studio, heard, stores } = visitor({
    [`${SESSION}/start`]: { challenge_id: 'cha_1', minutes: 10 },
    [`${SESSION}/finish`]: signedIn('one', 60),
    '/api/v1/me/passes': passes,
  });
  expect(await studio.signIn.isSignedIn()).toBe(false);
  await studio.signIn.start('ana@example.com', 'es');
  await studio.signIn.finish('cha_1', '12345678');
  await studio.read('/api/v1/me/passes');
  expect(heard.map(({ path, credentials }) => [path, credentials])).toEqual([
    [`${SESSION}/start`, 'omit'],
    [`${SESSION}/finish`, 'include'],
    ['/api/v1/me/passes', 'omit'],
  ]);
  expect(heard.at(-1)?.token).toBe('Bearer one');
  expect([...stores.browser.all.values()].join()).not.toContain('one');
});

it('renews a token shortly before its end, once for calls at the same moment', async () => {
  const { studio, heard, waits } = visitor({
    [`${SESSION}/finish`]: signedIn('one', 60),
    [`${SESSION}/renew`]: signedIn('two', 120),
    '/api/v1/me/passes': passes,
    '/api/v1/me/orders': passes,
  });
  await studio.signIn.finish('cha_1', '12345678');
  waits(59.5);
  await Promise.all([studio.read('/api/v1/me/passes'), studio.read('/api/v1/me/orders')]);
  expect(heard.map(({ path }) => path)).toEqual([
    `${SESSION}/finish`,
    `${SESSION}/renew`,
    '/api/v1/me/passes',
    '/api/v1/me/orders',
  ]);
  expect(heard.at(-1)?.token).toBe('Bearer two');
});

it('is still signed in at the next visit, where the studio lets that be', async () => {
  const answers = {
    [`${SESSION}/finish`]: signedIn('one', 60),
    [`${SESSION}/renew`]: signedIn('two', 6000),
  };
  const first = visitor(answers);
  await first.studio.signIn.finish('cha_1', '12345678');
  const next = visitor(answers, { tab: keep(), browser: first.stores.browser });
  expect(await next.studio.signIn.isSignedIn()).toBe(true);
  const never = visitor(answers);
  expect(await never.studio.signIn.isSignedIn()).toBe(false);
  expect(never.heard).toEqual([]);
});

it('sends the same press again with a new token when one was refused', async () => {
  const { studio, heard } = visitor({
    [`${SESSION}/finish`]: signedIn('one', 60),
    [`${SESSION}/renew`]: signedIn('two', 60),
    '/api/v1/bookings/create': (asked) =>
      isRefused(asked, 'two')
        ? problem('needs_sign_in')
        : { booking_id: 'bkg_1', state: 'booked', kept_until: null },
  });
  await studio.signIn.finish('cha_1', '12345678');
  const booked = await studio.act('/api/v1/bookings/create', { session_id: 'ses_1' });
  expect(booked.type).toBe('ok');
  const presses = heard.filter(({ path }) => path === '/api/v1/bookings/create');
  expect(presses.map(({ token }) => token)).toEqual(['Bearer one', 'Bearer two']);
  expect(new Set(presses.map(({ key }) => key)).size).toBe(1);
});

it('forgets a sign-in that ended, but not after a lost connection', async () => {
  let renewal: ReturnType<typeof problem> | null = null;
  const { studio, waits, stores } = visitor({
    [`${SESSION}/finish`]: signedIn('one', 60),
    [`${SESSION}/renew`]: () => renewal,
    '/api/v1/public/sites/here': () => null,
  });
  await studio.signIn.finish('cha_1', '12345678');
  waits(61);
  expect(await studio.signIn.isSignedIn()).toBe(false);
  expect(stores.browser.all.size).toBe(1);
  renewal = problem('needs_sign_in');
  expect(await studio.signIn.isSignedIn()).toBe(false);
  expect([stores.browser.all.size, stores.tab.all.size]).toEqual([0, 0]);
});

it('signs out here even when the call is lost', async () => {
  const { studio, heard } = visitor({
    [`${SESSION}/finish`]: signedIn('one', 60),
    [`${SESSION}/end`]: null,
  });
  await studio.signIn.finish('cha_1', '12345678');
  expect((await studio.signIn.signOut()).type).toBe('offline');
  expect(heard.find(({ path }) => path === `${SESSION}/end`)?.token).toBe('Bearer one');
  expect(await studio.signIn.isSignedIn()).toBe(false);
});

it('tells a builder that the address of the website is not listed', async () => {
  const here = { origin: 'https://new.example', listed: false, site_id: null };
  const { studio } = visitor({
    '/api/v1/checkout/check': null,
    '/api/v1/public/sites/here': here,
  });
  const outcome = await studio.act('/api/v1/checkout/check', { order_id: 'ord_1' });
  expect(outcome).toEqual({ type: 'not_listed', origin: 'https://new.example' });
});

it('sends people to our page and takes back only who left from here', async () => {
  const here = { origin: 'https://www.example.com', listed: true, site_id: 'sit_1' };
  let isLost = true;
  const { studio, heard, page } = visitor({
    '/api/v1/public/sites/here': here,
    [`${SESSION}/finish`]: () => (isLost ? null : signedIn('one', 60)),
  });
  expect(await studio.signIn.comeBack()).toBeNull();
  const left = await studio.signIn.goToOurPage(page.address());
  const { searchParams, pathname } = new URL(left.type === 'ok' ? left.value.url : '');
  expect(pathname).toBe('/sign-in/for-site');
  expect(searchParams.get('return_to')).toBe('https://www.example.com/account?of=me');
  const back = (state: string) => {
    page.become(`https://www.example.com/account?of=me&grant_code=g&state=${state}`);
    return studio.signIn.comeBack();
  };
  expect(await back('of-another')).toBeNull();
  const state = searchParams.get('state') ?? '';
  expect((await back(state))?.type).toBe('offline');
  isLost = false;
  expect((await studio.signIn.comeBack())?.type).toBe('ok');
  expect(heard.at(-1)?.input).toMatchObject({ type: 'grant', grant_code: 'g' });
  expect(page.address()).toBe('https://www.example.com/account?of=me');
  expect(await back(state)).toBeNull();
});

it('does nothing as someone else who signed in in another tab', async () => {
  const { studio, heard, stores, waits } = visitor({
    [`${SESSION}/finish`]: signedIn('ana', 60),
    [`${SESSION}/renew`]: signedIn('bea', 6000, true, 'sss_2'),
    '/api/v1/bookings/create': (asked) =>
      asked.token === 'Bearer bea' ? { state: 'booked' } : problem('needs_sign_in'),
  });
  const booked = () => studio.act('/api/v1/bookings/create', { session_id: 'ses_1' });
  await studio.signIn.finish('cha_1', '12345678');
  expect(await booked()).toMatchObject({ problem: { code: 'needs_sign_in' } });
  expect(heard.some(({ token }) => token === 'Bearer bea')).toBe(false);
  // The next call is of who is signed in now.
  expect((await booked()).type).toBe('ok');

  stores.tab.removeItem(`openmind ${AT}`);
  await studio.signIn.finish('cha_1', '12345678');
  waits(61);
  expect(await booked()).toMatchObject({ problem: { code: 'needs_sign_in' } });
});

it('signs in on a device whose clock is wrong', async () => {
  const { studio, heard } = visitor({
    [`${SESSION}/finish`]: signedIn('one', -600, false),
    '/api/v1/me/passes': passes,
  });
  await studio.signIn.finish('cha_1', '12345678');
  await studio.read('/api/v1/me/passes');
  expect(heard.at(-1)?.token).toBe('Bearer one');
});

it('counts for an A/B test without a sign-in, as the browser is told', async () => {
  const seen = '/api/v1/public/experiments/seen';
  const { studio, heard } = visitor({ [`${SESSION}/finish`]: signedIn('one', 60), [seen]: {} });
  await studio.signIn.finish('cha_1', '12345678');
  await studio.act(seen, { experiment_id: 'exp_1', visitor: 'v' });
  expect(heard.at(-1)?.token).toBeNull();
});

it('works in a browser that lets a page keep nothing', () => {
  const kept = careful(() => {
    throw new Error('not allowed');
  });
  kept.setItem('a', 'text');
  expect(kept.getItem('a')).toBe('text');
  kept.removeItem('a');
  expect(kept.getItem('a')).toBeNull();
});
