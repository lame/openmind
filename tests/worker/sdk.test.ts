import { mkdirSync } from 'node:fs';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { bookingFlow, type Keep, openmind } from '../../packages/sdk/src/index.ts';
import { serve } from './server.ts';
import { classFor, codeInMail, numberAt, type Owner, openStudio } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
// An address of its own, by which its emails are told from those of other tests.
const WEBSITE = 'https://kit.example.com';
let owner: Owner;

beforeAll(async () => {
  mkdirSync('.wrangler/tmp/email', { recursive: true });
  owner = await openStudio(server);
  await owner.post('/api/v1/company/go-live', {});
  await owner.post('/api/v1/sites/create', {
    name: 'Our website',
    origins: [WEBSITE],
    allows: { sign_in: true, payment: false },
  });
});
afterAll(() => server.close());

function keep(): Keep {
  const all = new Map<string, string>();
  return {
    getItem: (name) => all.get(name) ?? null,
    setItem: (name, text) => {
      all.set(name, text);
    },
    removeItem: (name) => {
      all.delete(name);
    },
  };
}

/** A browser asks first, before it sends anything but the simplest question. */
async function isLetAsk(page: string, path: string, method: string, headers: Headers) {
  const names = [...headers.keys()];
  if (names.length === 0) {
    return true;
  }
  const answer = await server.fetch(path, {
    method: 'OPTIONS',
    headers: {
      Origin: page,
      'Access-Control-Request-Method': method,
      'Access-Control-Request-Headers': names.join(','),
    },
  });
  const reader = answer.headers.get('Access-Control-Allow-Origin');
  const may = answer.headers.get('Access-Control-Allow-Headers')?.toLowerCase().split(/,\s*/);
  return (reader === '*' || reader === page) && names.every((name) => may?.includes(name));
}

/** The kit as a page at that address has it. A browser adds the address of the page by itself. */
function studioFor(page: string) {
  const fetch = async (address: string | URL | Request, asked: RequestInit = {}) => {
    const { pathname, search } = new URL(address instanceof Request ? address.url : address);
    const headers = { ...Object.fromEntries(new Headers(asked.headers)), Origin: page };
    const { method = 'GET', body } = asked;
    if (!(await isLetAsk(page, pathname, method, new Headers(asked.headers)))) {
      throw new TypeError('Failed to fetch');
    }
    const answer = await server.fetch(pathname + search, {
      method,
      headers,
      ...(typeof body === 'string' ? { body } : {}),
    });
    const readers = answer.headers.get('Access-Control-Allow-Origin');
    if (readers !== '*' && readers !== page) {
      throw new TypeError('Failed to fetch');
    }
    return new Response(await answer.text(), { status: answer.status });
  };
  return openmind(owner.origin, { fetch, tab: keep(), browser: keep() });
}

async function letPayAtDesk(studio_id: string): Promise<void> {
  const held = await owner.get(`/api/v1/studios/booking-rules?studio_id=${studio_id}`);
  const rules: unknown = held instanceof Object ? Reflect.get(held, 'rules') : undefined;
  await owner.post('/api/v1/studios/booking-rules/set', {
    studio_id,
    version: numberAt(held, 'version'),
    rules: Object.assign({}, rules, { without_pass: 'at_desk' }),
  });
}

it('takes someone new from the class to the booking, on a website', async () => {
  const { studio_id: studioId, session_id: sessionId } = await classFor(owner, 1);
  await owner.post('/api/v1/studios/open', { studio_id: studioId });
  await letPayAtDesk(studioId);
  const studio = studioFor(WEBSITE);
  const flow = bookingFlow(studio, { type: 'class', studioId, sessionId });
  await flow.begin();
  expect(flow.now().step.type).toBe('who');

  const since = performance.timeOrigin + performance.now();
  await flow.email('kit@example.com');
  const code = await codeInMail(since, 'kit.example.com');
  await flow.code('0000 0000');
  expect(flow.now()).toMatchObject({
    step: { type: 'code' },
    failure: { problem: { code: 'wrong_code' } },
  });
  await flow.code(code);
  expect(flow.now().step.type).toBe('name');
  await flow.name({ given_name: 'Kit', family_name: '' });
  expect(flow.now()).toMatchObject({
    step: { type: 'how', options: { outlook: 'pay_at_desk' } },
    failure: null,
  });
  await flow.book();
  const { step } = flow.now();
  expect(step).toMatchObject({ type: 'done', order: null, formsToSign: 0 });

  const mine = await studio.read('/api/v1/me/bookings');
  expect(mine).toMatchObject({ value: { coming: [{ session_id: sessionId, state: 'booked' }] } });
  const again = bookingFlow(studio, { type: 'class', studioId, sessionId });
  await again.begin();
  expect(again.now().step).toEqual(step);

  await studio.signIn.signOut();
  expect(await studio.read('/api/v1/me/bookings')).toMatchObject({
    problem: { code: 'needs_sign_in' },
  });
});

it('tells who builds a website that its address is not listed yet', async () => {
  const studio = studioFor('https://new.example');
  expect((await studio.read('/api/instance')).type).toBe('ok');
  const started = await studio.signIn.start('kit@example.com');
  expect(started).toEqual({ type: 'not_listed', origin: 'https://new.example' });
});

it('gives websites without a build step the kit in one piece', async () => {
  const script = await server.fetch('/sdk/v1.js');
  expect(script.headers.get('Access-Control-Allow-Origin')).toBe('*');
  const text = await script.text();
  for (const name of ['openmind', 'bookingFlow', 'mountPaymentBox']) {
    expect(text).toMatch(new RegExp(`export\\s*\\{[^}]*\\bas ${name}\\b`));
  }
  // Another file would come without leave to be read there.
  expect(text).not.toMatch(/\bimport\s*(?:\(|["'{*]|\w+\s+from)/);
  expect(text.length).toBeLessThan(20_000);
});

it('leads an agent from one address to the facts of the studio', async () => {
  const start = await server.fetch('/llms.txt');
  expect(start.headers.get('Content-Type')).toContain('text/plain');
  expect(await start.text()).toContain('/developers/sites.md');
  const about = await server.fetch('/developers/sites.md');
  expect(about.headers.get('Content-Type')).toContain('text/markdown');
  const problems = await server.fetch('/developers/problems.json');
  expect(problems.headers.get('Access-Control-Allow-Origin')).toBe('*');
  const leads = await server.fetch('/developers/studio.json', { redirect: 'manual' });
  expect(leads.headers.get('Location')).toBe('/api/v1/public/studio');
  expect(leads.headers.get('Access-Control-Allow-Origin')).toBe('*');
  const facts = await server.fetch('/developers/studio.json');
  expect(await facts.json()).toMatchObject({
    address: owner.origin,
    company: { name: 'Harbour Yoga' },
    studios: { items: [{ time_zone: 'America/New_York' }] },
    services: { items: [{ copy: { en: { name: 'Morning flow' } } }] },
  });
});
