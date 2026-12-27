import { expect, it } from 'vitest';
import type { Schemas } from '../calls.ts';
import { openmind } from '../client.ts';
import { keep, madeUp, problem } from '../testing.ts';
import { bookingFlow } from './flow.ts';
import type { Step, Wanted } from './steps.ts';

const SESSION = '/api/v1/sites/session';
const OPTIONS = '/api/v1/bookings/options';
const CREATE = '/api/v1/bookings/create';
const START = '/api/v1/checkout/start';
const CHECK = '/api/v1/checkout/check';
const LEAVE = '/api/v1/checkout/leave';
const HERE = '/api/v1/public/sites/here';

const wanted: Wanted = { type: 'class', studioId: 'stu_1', sessionId: 'ses_1' };
const signedIn = {
  type: 'signed_in',
  token: 'one',
  site_session_id: 'sss_1',
  ends_at: '2027-01-05T13:00:00Z',
  renews: false,
  new_here: false,
};
const options = (outlook: Schemas['Outlook'], more: object = {}) => ({
  outlook,
  passes: [],
  offers: ['prd_1'],
  ...more,
});
const keptPlace = { booking_id: 'bkg_1', state: 'held' };
const box = { url: 'https://book.example.com/pay/box#obt.1', ends_at: '2027-01-05T12:30:00Z' };
const checkout = (
  state: Schemas['OrderState'],
  more: object = {},
): Readonly<Record<string, unknown>> => ({
  order: { order_id: 'ord_1', state },
  payment: null,
  place: null,
  box: null,
  ...more,
});
const place = (state: Schemas['BookingState']) => ({
  booking_id: 'bkg_1',
  session_id: 'ses_1',
  state,
  kept_until: state === 'held' ? '2027-01-05T12:10:00Z' : null,
});
const toPay = checkout('awaiting_payment', { box, place: place('held') });
const who = { given_name: 'Ana', family_name: '', forms_to_sign: 1 };

/** Someone who is signed in already, unless the answers say something else. */
async function visitor(answers: Parameters<typeof madeUp>[0], what: Wanted = wanted) {
  const { fetch, heard } = madeUp({
    [`${SESSION}/finish`]: signedIn,
    [`${SESSION}/who`]: who,
    [HERE]: { listed: true, site_id: 'sit_1', origin: 'https://www.example.com' },
    ...answers,
  });
  const studio = openmind('https://book.example.com', {
    fetch,
    now: () => Date.parse('2027-01-05T12:00:00Z'),
    tab: keep(),
    browser: keep(),
    page: { address: () => null, become: () => undefined },
  });
  await studio.signIn.finish('cha_1', '12345678');
  heard.splice(0);
  const returnTo = 'https://www.example.com/book';
  const flow = bookingFlow(studio, what, { returnTo });
  const seen: Step['type'][] = [];
  flow.subscribe(({ step }) => {
    if (seen.at(-1) !== step.type) {
      seen.push(step.type);
    }
  });
  const paths = () => heard.map(({ path }) => path.split('?')[0]);
  const reloaded = () => bookingFlow(studio, what, { returnTo });
  return { studio, flow, heard, seen, paths, reloaded };
}

it('books with a pass', async () => {
  const { flow, heard } = await visitor({
    [OPTIONS]: options('uses_pass', { pass_id: 'pas_1' }),
    [CREATE]: { booking_id: 'bkg_1', state: 'booked' },
  });
  await flow.begin();
  expect(flow.now().step).toMatchObject({ type: 'how', options: { pass_id: 'pas_1' } });
  await flow.book('pas_1');
  expect(heard.find(({ path }) => path === CREATE)?.input).toEqual({
    session_id: 'ses_1',
    person_id: null,
    pass_id: 'pas_1',
  });
  const step = { type: 'done', booking: 'bkg_1', order: null, formsToSign: 1 };
  expect(flow.now()).toEqual({ step, isBusy: false, failure: null });
});

it('takes someone new from their email to the choice', async () => {
  const { studio, flow, seen } = await visitor({
    [`${SESSION}/start`]: { challenge_id: 'cha_1', minutes: 10 },
    [`${SESSION}/finish`]: { ...signedIn, new_here: true },
    [`${SESSION}/end`]: {},
    '/api/v1/me/update': {},
    [OPTIONS]: options('pay_now'),
  });
  await studio.signIn.signOut();
  await flow.begin();
  await flow.email('new@example.com');
  await flow.code('12345678');
  await flow.name({ given_name: 'New', family_name: '' });
  expect(seen).toEqual(['choose', 'who', 'code', 'name', 'how']);
});

it('stays at the code when it was wrong, and sends a second factor to our page', async () => {
  let answer: ReturnType<typeof problem> | { type: string; url: string } = problem('wrong_code');
  const { flow } = await visitor({
    [`${SESSION}/start`]: { challenge_id: 'cha_1', minutes: 10 },
    [`${SESSION}/finish`]: () => answer,
  });
  await flow.email('ana@example.com');
  await flow.code('00000000');
  expect(flow.now()).toMatchObject({
    step: { type: 'code' },
    failure: { problem: { code: 'wrong_code' } },
  });
  answer = { type: 'continue', url: 'https://book.example.com/sign-in/for-site' };
  await flow.code('12345678');
  expect(flow.now()).toMatchObject({
    step: { type: 'elsewhere', why: 'second_factor' },
    failure: null,
  });
});

it('keeps a place, shows the box, and says that they are booked once it is paid', async () => {
  let now = toPay;
  let isKept = false;
  const { flow, heard, paths } = await visitor({
    [OPTIONS]: () => (isKept ? options('booked', keptPlace) : options('pay_now')),
    [CREATE]: () => {
      isKept = true;
      return keptPlace;
    },
    [START]: toPay,
    [CHECK]: () => now,
  });
  await flow.begin();
  await flow.buy('prd_1', { code: '', siteData: { campaign: 'spring' } });
  expect(paths().slice(-3)).toEqual([CREATE, OPTIONS, START]);
  expect(heard.at(-1)?.input).toEqual({
    studio_id: 'stu_1',
    lines: [{ product_id: 'prd_1', for_person_id: null }],
    booking_id: 'bkg_1',
    site_data: { campaign: 'spring' },
  });
  expect(flow.now().step).toMatchObject({
    type: 'pay',
    box,
    keptUntil: '2027-01-05T12:10:00Z',
  });
  now = { ...toPay, payment: { state: 'processing' } };
  await flow.look();
  expect(flow.now().step).toEqual({ type: 'asking', orderId: 'ord_1' });
  now = checkout('paid', { place: place('booked') });
  await flow.look();
  expect(flow.now().step).toMatchObject({ type: 'done', booking: 'bkg_1', order: 'ord_1' });
});

/** Someone at the box, for the place that is kept. */
async function atTheBox(answers: Parameters<typeof visitor>[0]) {
  const all = {
    [OPTIONS]: options('booked', keptPlace),
    [CREATE]: keptPlace,
    [START]: toPay,
    ...answers,
  };
  const found = await visitor(all);
  await found.flow.begin();
  await found.flow.buy('prd_1');
  expect(found.flow.now().step.type).toBe('pay');
  return found;
}

it('says what became of money that came too late', async () => {
  const late = checkout('paid', { place: place('waitlisted') });
  const over = checkout('void');
  // Only the next order makes the server end this one.
  const timeIsOver = checkout('awaiting_payment', { payment: { state: 'failed' } });
  const back = checkout('void', { payment: { state: 'failed', failure: 'sent_back' } });
  const pack = checkout('paid', { place: place('cancelled') });
  const steps = [];
  for (const answer of [late, over, timeIsOver, back, pack]) {
    const { flow } = await atTheBox({ [CHECK]: answer });
    await flow.look();
    steps.push(flow.now().step);
  }
  expect(steps).toEqual([
    { type: 'waiting', booking: 'bkg_1', order: 'ord_1' },
    { type: 'stopped', why: { type: 'order_over' } },
    { type: 'stopped', why: { type: 'order_over' } },
    { type: 'stopped', why: { type: 'money_goes_back' } },
    { type: 'done', booking: null, order: 'ord_1', formsToSign: 1 },
  ]);
});

it('goes back to the choice after giving an order up, unless it was just paid', async () => {
  let left = checkout('void');
  const { flow } = await atTheBox({ [LEAVE]: () => left });
  await flow.leave();
  expect(flow.now().step).toMatchObject({ type: 'how' });
  await flow.leave();
  expect(flow.now().step).toMatchObject({ type: 'how' });
  await flow.buy('prd_1');
  left = checkout('paid', { place: place('booked') });
  await flow.leave();
  expect(flow.now().step).toMatchObject({ type: 'done', booking: 'bkg_1' });
});

it('goes on with the same order after a reload, and forgets it once it is paid', async () => {
  let now = toPay;
  const { reloaded, paths } = await atTheBox({ [CHECK]: () => now });
  const again = reloaded();
  await again.begin();
  expect(again.now().step).toMatchObject({ type: 'pay', order: { order_id: 'ord_1' } });
  now = checkout('paid', { place: place('booked') });
  await again.look();
  const later = reloaded();
  await later.begin();
  expect(later.now().step.type).toBe('how');
  expect(paths().filter((path) => path === START).length).toBe(1);
});

it('asks about the order first when the sign-in ended while someone paid', async () => {
  let now: Readonly<Record<string, unknown>> = problem('needs_sign_in');
  const { flow, paths } = await atTheBox({
    [`${SESSION}/start`]: { challenge_id: 'cha_1', minutes: 10 },
    [CHECK]: () => now,
  });
  await flow.look();
  expect(flow.now().step.type).toBe('who');
  await flow.email('ana@example.com');
  now = checkout('paid', { place: place('booked') });
  await flow.code('12345678');
  expect(flow.now().step).toMatchObject({ type: 'done', order: 'ord_1' });
  expect(paths().filter((path) => path === START).length).toBe(1);
});

it('leaves the order of someone else alone', async () => {
  const { reloaded } = await atTheBox({ [CHECK]: problem('not_found') });
  const again = reloaded();
  await again.begin();
  expect(again.now()).toMatchObject({ step: { type: 'how' }, failure: null });
});

it('looks again when the box said so during another look', async () => {
  const answers = [toPay, checkout('paid', { place: place('booked') })];
  const { flow } = await atTheBox({ [CHECK]: () => answers.shift() ?? null });
  await Promise.all([flow.look(), flow.look()]);
  expect(flow.now().step.type).toBe('done');
});

it('buys things without a class only after a press', async () => {
  const lines = [{ product_id: 'prd_2' }];
  const things: Wanted = { type: 'products', studioId: 'stu_1', lines };
  const { flow, heard, paths } = await visitor({ [START]: { ...toPay, place: null } }, things);
  await flow.begin();
  expect(flow.now().step).toEqual({ type: 'order' });
  expect(paths()).not.toContain(START);
  await flow.order({ code: 'SPRING' });
  expect(heard.at(-1)?.input).toEqual({
    studio_id: 'stu_1',
    lines,
    booking_id: null,
    code: 'SPRING',
  });
  expect(flow.now().step).toMatchObject({ type: 'pay', keptUntil: null });
});

it('shows what can be done instead when the last place was taken', async () => {
  let isFull = false;
  const { flow } = await visitor({
    [OPTIONS]: () => options(isFull ? 'can_wait' : 'uses_pass'),
    [CREATE]: () => {
      isFull = true;
      return problem('session_full');
    },
  });
  await flow.begin();
  await flow.book();
  expect(flow.now()).toMatchObject({
    step: { type: 'how', options: { outlook: 'can_wait' } },
    failure: { problem: { code: 'session_full' } },
  });
});

it('asks for the name again of someone who left before they said it', async () => {
  const { flow } = await visitor({ [`${SESSION}/who`]: { ...who, given_name: '' } });
  await flow.begin();
  expect(flow.now().step.type).toBe('name');
});

it('waits in line, and says so at once to who waits already', async () => {
  const waiting = { booking_id: 'bkg_1', state: 'waitlisted' };
  const { flow, heard } = await visitor({ [OPTIONS]: options('can_wait'), [CREATE]: waiting });
  await flow.begin();
  await flow.wait();
  expect(heard.at(-1)?.input).toMatchObject({ wait: true });
  expect(flow.now().step).toEqual({ type: 'waiting', booking: 'bkg_1', order: null });
  const again = await visitor({ [OPTIONS]: options('booked', waiting) });
  await again.flow.begin();
  expect(again.flow.now().step).toEqual({ type: 'waiting', booking: 'bkg_1', order: null });
});

it('says why a class cannot be booked', async () => {
  const { flow } = await visitor({
    [OPTIONS]: options('not_possible', { problem: 'too_early', opens_at: '2027-01-06T12:00:00Z' }),
  });
  await flow.begin();
  expect(flow.now().step).toEqual({
    type: 'stopped',
    why: { type: 'not_possible', code: 'too_early', opensAt: '2027-01-06T12:00:00Z' },
  });
});

it('sends a press whose answer was lost again under the same key, and only that one', async () => {
  let isLost = true;
  const { flow, heard } = await visitor({
    [OPTIONS]: options('uses_pass'),
    [CREATE]: () => (isLost ? null : { booking_id: 'bkg_1', state: 'booked' }),
  });
  await flow.begin();
  await flow.book();
  expect(flow.now()).toMatchObject({ step: { type: 'how' }, failure: { type: 'offline' } });
  isLost = false;
  await flow.book();
  await flow.book();
  const keys = heard.filter(({ path }) => path === CREATE).map(({ key }) => key);
  expect([keys[0] === keys[1], keys[1] === keys[2]]).toEqual([true, false]);
});

it('does one thing at a time', async () => {
  const { flow, paths } = await visitor({
    [OPTIONS]: options('uses_pass'),
    [CREATE]: { booking_id: 'bkg_1', state: 'booked' },
  });
  await flow.begin();
  await Promise.all([flow.book(), flow.book(), flow.look()]);
  expect(paths().filter((path) => path === CREATE).length).toBe(1);
});

it('sends people to our pages, or to their email, when that is what is needed', async () => {
  const url = 'https://book.example.com/account';
  let answer = problem('on_our_pages_only', { url });
  const { flow } = await visitor({ [OPTIONS]: options('uses_pass'), [CREATE]: () => answer });
  await flow.begin();
  await flow.book();
  expect(flow.now().step).toEqual({ type: 'elsewhere', url, why: 'our_pages_only' });
  answer = problem('needs_sign_in');
  await flow.book();
  expect(flow.now().step).toEqual({ type: 'who' });
});
