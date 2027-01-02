import { setTimeout as pause } from 'node:timers/promises';
import { at, codeNow, numberAt, openStudio, type Reachable, textAt, texts } from '../studio.ts';

const SITE_ORIGIN = 'http://localhost:3000';
const ZONE = 'America/New_York';
const STRONG_FOR = 9 * 60_000;
const CODE_TIMEOUT = 20_000;
const CODE_POLL = 50;

export type Role =
  'owner' | 'admin' | 'manager' | 'front_desk' | 'instructor' | 'bookkeeper' | 'marketer';

export type Query = Readonly<Record<string, string | number | boolean | null | undefined>>;

export type RawRequest = NonNullable<Parameters<Reachable['fetch']>[1]>;

export type RawAnswer = Awaited<ReturnType<Reachable['fetch']>>;

export interface Caller {
  get(path: string, query?: Query): Promise<unknown>;
  post(path: string, input: object): Promise<unknown>;
  refused(path: string, input?: object): Promise<string>;
}

export type Person = Caller & {
  person_id: string;
  email: string;
  role_grant_id: string | null;
  needs_name: boolean;
  ip: string;
  strong(): Promise<void>;
  /** What signs their browser in. */
  cookie(): string;
};

export interface Waiver {
  form_id: string;
  edition: number;
}

export interface Cast {
  server: Reachable;
  origin: string;
  owner: Person;
  studio_id: string;
  service_id: string;
  product_id: string;
  mails: {
    expect(address: string, ...words: string[]): void;
    never(address: string, ...words: string[]): void;
    expected(): number;
    missing(): Promise<string[]>;
    forbidden(): Promise<string[]>;
  };
  hires(given_name: string, role: Role, studio_id?: string): Promise<Person>;
  /** The same, before they add a second factor. */
  joins(given_name: string, role: Role): Promise<Person>;
  client(email: string): Promise<Person>;
  siteSignIn(email: string, ip: string): Promise<string>;
  site(token: string, ip: string): Caller;
  bearer(token: string, ip: string, origin?: string): Caller;
  raw(path: string, asked?: RawRequest): Promise<RawAnswer>;
}

interface Wanted {
  address: string;
  words: string[];
}

class State {
  readonly server: Reachable;
  readonly origin: string;
  presses = 0;
  ips = 0;
  readonly usedCodes = new Set<string>();
  readonly wanted: Wanted[] = [];
  readonly unwanted: Wanted[] = [];
  constructor(server: Reachable, origin: string) {
    this.server = server;
    this.origin = origin;
  }
}

interface Seed {
  person_id: string;
  email: string;
  role_grant_id?: string | null;
  needs_name?: boolean;
  secret?: string | null;
  codes?: string[];
}

interface How {
  headers: () => Record<string, string>;
  origin: string | null;
  ip: string;
  after?: (response: RawAnswer) => void;
}

interface Auth {
  secret: string | null;
  codes: string[];
  step: number;
  until: number;
}

interface Where {
  ip: string;
  origin: string;
}

type Fresh = (path: string, input: object) => Promise<unknown>;

export function listAt(answer: unknown, ...path: readonly (string | number)[]): readonly unknown[] {
  const value = at(answer, path);
  if (!Array.isArray(value)) throw new Error(`no list at ${path.join('.')}`);
  return value;
}

export function withQuery(path: string, query: Query): string {
  const params = new URLSearchParams();
  for (const [name, value] of Object.entries(query)) {
    if (value !== undefined && value !== null) params.set(name, String(value));
  }
  return params.size === 0 ? path : `${path}?${params.toString()}`;
}

const nextKey = (state: State): string =>
  `journey-press-${String((state.presses += 1)).padStart(6, '0')}`;

const nextIp = (state: State): string => `192.0.2.${String((++state.ips % 250) + 1)}`;

export async function readAnswer(response: RawAnswer, what = 'request'): Promise<unknown> {
  const answer: unknown = await response.json();
  if (response.status !== 200) throw new Error(`${what}: ${JSON.stringify(answer)}`);
  return answer;
}

function caller(state: State, how: How): Caller {
  const ask = async (method: string, path: string, input?: object): Promise<RawAnswer> => {
    const headers: Record<string, string> = { ...how.headers(), 'CF-Connecting-IP': how.ip };
    if (how.origin !== null) headers['Origin'] = how.origin;
    const asked: RawRequest = { method, headers };
    if (method === 'POST') {
      headers['Idempotency-Key'] = nextKey(state);
      asked.body = JSON.stringify(input ?? {});
    }
    const response = await state.server.fetch(path, asked);
    how.after?.(response);
    return response;
  };
  const send = async (method: string, path: string, input?: object): Promise<unknown> =>
    readAnswer(await ask(method, path, input), path);
  return {
    get: (path, query) => send('GET', query === undefined ? path : withQuery(path, query)),
    post: (path, input) => send('POST', path, input),
    refused: async (path, input) => {
      const method = input === undefined ? 'GET' : 'POST';
      const response = await ask(method, path, input);
      const answer: unknown = await response.json();
      if (response.status === 200) throw new Error(`expected a refusal from ${method} ${path}`);
      return textAt(answer, 'code');
    },
  };
}

async function anonPost(state: State, path: string, input: object, where: Where) {
  const headers: Record<string, string> = {
    Origin: where.origin,
    'Idempotency-Key': nextKey(state),
  };
  headers['CF-Connecting-IP'] = where.ip;
  return state.server.fetch(path, { method: 'POST', headers, body: JSON.stringify(input) });
}

async function mailTexts(state: State, address: string): Promise<string[]> {
  const path = `/api/try-out/mail?to=${encodeURIComponent(address)}`;
  const answer = await readAnswer(await state.server.fetch(path), 'try-out mail');
  return listAt(answer, 'items').map(
    (item) => `${textAt(item, 'subject')}\n${textAt(item, 'text')}`,
  );
}

async function nextCode(state: State, email: string): Promise<string> {
  const found = (await mailTexts(state, email)).join('\n').match(/\b\d{4} \d{4}\b/g);
  return found?.find((one) => !state.usedCodes.has(one)) ?? '';
}

async function waitForCode(state: State, email: string): Promise<string> {
  const until = nowMs() + CODE_TIMEOUT;
  let code = await nextCode(state, email);
  // By hand, because the tests in browsers use this too, and they have another `expect`.
  while (code === '' && nowMs() < until) {
    await pause(CODE_POLL);
    code = await nextCode(state, email);
  }
  if (code === '') throw new Error(`no code came to ${email}`);
  state.usedCodes.add(code);
  return code;
}

async function enter(state: State, email: string, ip: string, site: boolean) {
  const where = { ip, origin: site ? SITE_ORIGIN : state.origin };
  const base = site ? '/api/v1/sites/session' : '/api/v1/auth/email';
  const start = await anonPost(state, `${base}/start`, { email, language: 'en' }, where);
  const sent = await readAnswer(start, `${base}/start`);
  const challenge_id = textAt(sent, 'challenge_id');
  const code = await waitForCode(state, email);
  const body = site ? { type: 'code', challenge_id, code } : { challenge_id, code, client: 'web' };
  const finish = await anonPost(state, `${base}/finish`, body, where);
  const answer = await readAnswer(finish, `${base}/finish`);
  if (textAt(answer, 'type') !== 'signed_in') throw new Error('a second step was asked for');
  return { finish, answer };
}

async function signInEmail(state: State, email: string, ip: string) {
  const { finish, answer } = await enter(state, email, ip, false);
  const cookie = finish.headers.get('Set-Cookie')?.split(';')[0] ?? '';
  if (cookie === '') throw new Error('sign-in gave no cookie');
  const person_id = textAt(answer, 'person_id');
  return { cookie, person_id, needs_name: at(answer, ['needs_name']) === true };
}

async function strengthen(api: Caller, postFresh: Fresh, auth: Auth) {
  if (nowMs() < auth.until) return;
  const secret = auth.secret;
  if (secret === null) {
    const started = await postFresh('/api/v1/auth/authenticator/start', {});
    const found = textAt(started, 'secret');
    const ok = await api.post('/api/v1/auth/authenticator/confirm', { code: codeNow(found) });
    auth.secret = found;
    auth.codes = texts(at(ok, ['codes']));
    auth.step = Math.floor(nowMs() / 30_000);
  } else {
    const started = await api.post('/api/v1/auth/second-step/start', {});
    const step = Math.floor(nowMs() / 30_000);
    const byCode = step > auth.step;
    const code = byCode ? codeNow(secret) : auth.codes.shift();
    if (code === undefined) throw new Error('no recovery code is left');
    if (byCode) auth.step = step;
    const proof = byCode ? { type: 'authenticator', code } : { type: 'recovery_code', code };
    const challenge_id = textAt(started, 'challenge_id');
    await api.post('/api/v1/auth/second-step/finish', { challenge_id, client: 'web', proof });
  }
  auth.until = nowMs() + STRONG_FOR;
}

function personActor(state: State, seed: Seed, cookie: string, ip: string): Person {
  let kept = cookie;
  const after = (response: RawAnswer): void => {
    kept = response.headers.get('Set-Cookie')?.split(';')[0] ?? kept;
  };
  const api = caller(state, { headers: () => ({ Cookie: kept }), origin: state.origin, ip, after });
  const secret = seed.secret ?? null;
  const auth: Auth = {
    secret,
    codes: [...(seed.codes ?? [])],
    step: secret === null ? 0 : Math.floor(nowMs() / 30_000),
    until: secret === null ? 0 : nowMs() + STRONG_FOR,
  };
  const postFresh = async (path: string, input: object): Promise<unknown> => {
    try {
      return await api.post(path, input);
    } catch (error) {
      if (!(error instanceof Error && error.message.includes('needs_fresh_sign_in'))) throw error;
      const done = await signInEmail(state, seed.email, ip);
      if (done.person_id !== seed.person_id) throw new Error('signed in as someone else');
      kept = done.cookie;
      return api.post(path, input);
    }
  };
  return {
    ...api,
    person_id: seed.person_id,
    email: seed.email,
    role_grant_id: seed.role_grant_id ?? null,
    needs_name: seed.needs_name === true,
    ip,
    strong: async () => strengthen(api, postFresh, auth),
    cookie: () => kept,
  };
}

async function hire(
  state: State,
  owner: Person,
  asked: { given_name: string; role: Role; studio_id?: string | undefined },
) {
  await owner.strong();
  const { given_name, role, studio_id } = asked;
  const email = `${given_name.toLowerCase()}@example.com`;
  const made = await owner.post('/api/v1/people/create', {
    details: { given_name, family_name: familyOf(given_name) },
    email,
  });
  const person_id = textAt(made, 'person_id');
  const given = await owner.post('/api/v1/team/give-role', {
    person_id,
    role: { type: 'named', role },
    email,
    ...(studio_id === undefined ? {} : { studio_id }),
  });
  const ip = nextIp(state);
  const done = await signInEmail(state, email, ip);
  const role_grant_id = textAt(given, 'role_grant_id');
  return personActor(state, { person_id, email, role_grant_id }, done.cookie, ip);
}

async function clientOf(state: State, email: string): Promise<Person> {
  const ip = nextIp(state);
  const done = await signInEmail(state, email, ip);
  const seed = { person_id: done.person_id, email, needs_name: done.needs_name };
  return personActor(state, seed, done.cookie, ip);
}

async function siteSignIn(state: State, email: string, ip: string): Promise<string> {
  const { answer } = await enter(state, email, ip, true);
  return textAt(answer, 'token');
}

function bearer(state: State, token: string, ip: string, origin: string | null): Caller {
  return caller(state, { headers: () => ({ Authorization: `Bearer ${token}` }), origin, ip });
}

async function mailGaps(state: State, list: readonly Wanted[], present: boolean) {
  const gaps: string[] = [];
  for (const one of list) {
    const mails = await mailTexts(state, one.address);
    const has = mails.some((text) => one.words.every((word) => text.includes(word)));
    if (has !== present) gaps.push(`${one.address}: ${one.words.join(' ')}`);
  }
  return gaps;
}

export async function makeCast(server: Reachable): Promise<Cast> {
  const opened = await openStudio(server);
  const state = new State(server, opened.origin);
  const me = await opened.get('/api/v1/me');
  const seed: Seed = { person_id: textAt(me, 'person_id'), email: 'ana@example.com' };
  seed.secret = opened.secret;
  seed.codes = [...opened.recovery_codes];
  const owner = personActor(state, seed, opened.cookie(), nextIp(state));
  await owner.strong();
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  await owner.post('/api/v1/studios/open', { studio_id });
  await owner.post('/api/v1/company/go-live', {});
  const service_id = await makeService(owner, { name: 'Morning flow' });
  const product = await owner.post('/api/v1/products/create', {
    terms: { type: 'pack', uses: 10, valid: { starts: 'purchase', lasts: { type: 'forever' } } },
    copy: { en: { name: 'Ten visits' } },
    on_sale: true,
    coverage: [{}],
    price: 15_000,
  });
  return {
    server,
    origin: state.origin,
    owner,
    studio_id,
    service_id,
    product_id: textAt(product, 'product_id'),
    mails: {
      expect: (address, ...words) => state.wanted.push({ address, words }),
      never: (address, ...words) => state.unwanted.push({ address, words }),
      expected: () => state.wanted.length,
      missing: () => mailGaps(state, state.wanted, true),
      forbidden: () => mailGaps(state, state.unwanted, false),
    },
    hires: async (given_name, role, studio_id) => {
      const person = await hire(state, owner, { given_name, role, studio_id });
      // Until then they are only a client.
      await person.strong();
      return person;
    },
    joins: (given_name, role) => hire(state, owner, { given_name, role }),
    client: (email) => clientOf(state, email),
    siteSignIn: (email, ip) => siteSignIn(state, email, ip),
    site: (token, ip) => bearer(state, token, ip, SITE_ORIGIN),
    bearer: (token, ip, origin) => bearer(state, token, ip, origin ?? null),
    raw: (path, asked) => server.fetch(path, asked),
  };
}

export const nowMs = (): number => performance.timeOrigin + performance.now();

export function localDay(ms: number = nowMs()): string {
  return new Intl.DateTimeFormat('en-CA', { timeZone: ZONE }).format(new Date(ms));
}
const TIME = new Intl.DateTimeFormat('en-GB', { timeZone: ZONE, timeStyle: 'short' });

export function localTime(ms: number = nowMs()): string {
  return TIME.format(new Date(ms));
}

/** Two hours ahead, or four where the clock goes back and shows that hour twice: such a time is refused. */
export function soon(): number {
  const hour = 3_600_000;
  const ms = nowMs() + 2 * hour;
  const isTwice = [ms - hour, ms + hour].some((other) => localTime(other) === localTime(ms));
  return isTwice ? ms + 2 * hour : ms;
}

function dayMs(day: string): number {
  const [year, month, date] = [day.slice(0, 4), day.slice(5, 7), day.slice(8, 10)].map(Number);
  return Date.UTC(year ?? 0, (month ?? 0) - 1, date ?? 0);
}

export function dayPlus(day: string, count: number): string {
  return new Date(dayMs(day) + count * 86_400_000).toISOString().slice(0, 10);
}

export function lastMonday(today: string): string {
  const ms = dayMs(today);
  const sinceMonday = (new Date(ms).getUTCDay() + 6) % 7;
  return new Date(ms - (sinceMonday + 7) * 86_400_000).toISOString().slice(0, 10);
}

const WEEKDAY = new Intl.DateTimeFormat('en-US', { timeZone: 'UTC', weekday: 'long' });

export const weekdayOf = (day: string): string => WEEKDAY.format(dayMs(day)).toLowerCase();

export const aFutureDay = (): string => dayPlus(localDay(), 3);

const FAMILIES = ['Brook', 'Cole', 'Hart', 'Lane', 'Reed', 'Stone', 'West'] as const;

/** The same for the same first name, so that two records can be of one person. */
const familyOf = (given: string): string =>
  FAMILIES[((given.codePointAt(0) ?? 0) + given.length) % FAMILIES.length] ?? FAMILIES[0];

export async function makeClient(caller: Caller, given_name: string, email?: string) {
  const details = { given_name, family_name: familyOf(given_name) };
  const body = email === undefined ? { details } : { details, email };
  return textAt(await caller.post('/api/v1/people/create', body), 'person_id');
}

export function plan(time: string, capacity: number, instructor_id?: string): object {
  const base = { time, minutes: 60, capacity };
  return instructor_id === undefined ? base : { ...base, instructor_id };
}

export async function classOn(
  caller: Pick<Caller, 'post'>,
  where: {
    studio_id: string;
    service_id: string;
    day: string;
    time: string;
    capacity: number;
    instructor_id?: string;
  },
) {
  const { studio_id, service_id, day, time, capacity, instructor_id } = where;
  const p = plan(time, capacity, instructor_id);
  const made = await caller.post('/api/v1/sessions/create', {
    studio_id,
    service_id,
    day,
    plan: p,
  });
  return textAt(made, 'session_id');
}

export async function book(
  caller: Caller,
  where: { studio_id: string; session_id: string; person_id: string; when_full?: 'wait' },
) {
  const { studio_id, session_id, person_id, when_full } = where;
  const base = { studio_id, session_id, person_id };
  return caller.post('/api/v1/desk/book', when_full === undefined ? base : { ...base, when_full });
}

export async function makeService(
  caller: Pick<Caller, 'post'>,
  what: { name: string; kind?: string; capacity?: number },
) {
  const { name, kind = 'class', capacity = 12 } = what;
  const copy = { en: { name } };
  const body = { kind, copy, minutes: 60, default_capacity: capacity, delivery: 'in_person' };
  return textAt(await caller.post('/api/v1/services/create', body), 'service_id');
}

export async function publishWaiver(cast: Cast, service_id: string, name: string): Promise<Waiver> {
  const owner = cast.owner;
  await owner.strong();
  const content = { copy: { en: { title: name, text: 'I agree to take part safely.' } } };
  const made = await owner.post('/api/v1/forms/create', { kind: 'waiver', name, content });
  const form_id = textAt(made, 'form_id');
  const first = { form_id, content, sign_again: 'everyone', version: 1 };
  await owner.post('/api/v1/forms/publish', first);
  const listed = await owner.get('/api/v1/forms/office');
  const found = listAt(listed, 'items').find((one) => textAt(one, 'form_id') === form_id);
  if (found === undefined) throw new Error(`form ${form_id} is not listed`);
  const asked_for = { type: 'services', service_ids: [service_id] };
  const version = numberAt(found, 'version');
  await owner.post('/api/v1/forms/services/set', { form_id, asked_for, version });
  return { form_id, edition: numberAt(found, 'published', 'edition') };
}
