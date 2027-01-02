import { createMemoryHistory } from '@tanstack/react-router';
import { configure, fireEvent, render, screen } from '@testing-library/react';
import type { Schemas } from '../api/client.ts';
import { App } from '../app/app.tsx';
import type { AppLanguage } from '../i18n/messages.ts';
import type { Platform } from '../platform/platform.ts';

// One second is the library's own limit. It is too short for the first page of a file while Rust is
// compiled on the same machine, as the commit hooks do.
configure({ asyncUtilTimeout: 10_000 });

/** What the made-up server says to a path. A list is one answer after another; the last one stays. */
export type Answers = Readonly<Record<string, unknown>>;

/** What was sent, in order. */
export interface Sent {
  readonly path: string;
  readonly input: unknown;
  readonly key: string | null;
}

export const refused = (
  code: Schemas['ProblemCode'],
  fields: Schemas['FieldProblem'][] = [],
  params: Record<string, string | number> = {},
) => Response.json({ code, status: 409, reference: 'ref_1', fields, params }, { status: 409 });

/**
 * What pages send by themselves: every page counts its browser, and a long form is kept with each of
 * its steps. Only the tests of that ask about it.
 */
const BY_THEMSELVES = [
  '/api/v1/browsers/note',
  '/api/v1/started/keep',
  '/api/v1/started/drop',
] as const;

/** The connection is lost. */
export const LOST = Symbol('lost');
/** The answer does not come. */
export const NEVER = Symbol('never');

export const harbour: Schemas['Instance'] = {
  name: 'Harbour Yoga',
  brand: { color: null },
  languages: ['en', 'es'],
  sign_in_with: [],
  api: { oldest: 1, newest: 1 },
  connection: 'post_quantum',
  features: [],
  desk_computer: false,
};

export const ana: Schemas['Me'] = {
  person_id: 'per_1',
  given_name: 'Ana',
  family_name: 'Diaz',
  roles: [],
  permissions: [],
  has_password: false,
  needs_second_factor: false,
  second_ways: [],
  strong: false,
  has_desk_pin: false,
};

export const noPasskeys: Platform['passkeys'] = {
  works: false,
  use: () => Promise.resolve(null),
  make: () => Promise.resolve(null),
  canOffer: () => Promise.resolve(false),
  offer: () => Promise.resolve(null),
  tellKept: () => Promise.resolve(),
};

export const device: Platform = {
  passkeys: noPasskeys,
  kept: keeper(),
  lasting: remembers(),
  lengthOf: () => Promise.resolve(null),
  holdPage: () => () => undefined,
  origin: 'https://studio.example',
  leave: () => undefined,
  listen: () => () => undefined,
  chance: () => 0,
  copy: () => Promise.resolve(true),
  cardForm: () => Promise.resolve(null),
  shrink: () => Promise.resolve(null),
  portrait: () => Promise.resolve(null),
  page: () => Promise.resolve(null),
  sketch: () => Promise.resolve(),
  camera: () => Promise.resolve(null),
  saveCode: () => Promise.resolve(false),
  print: () => undefined,
  saveFile: () => undefined,
  saveText: () => undefined,
  timeZone: 'America/New_York',
  now: () => new Date('2027-01-05T14:00:00Z'),
};

export function remembers(all: Readonly<Record<string, string>> = {}): Platform['lasting'] {
  const known = new Map(Object.entries(all));
  return {
    read: (name) => known.get(name) ?? null,
    put: (name, text) => {
      known.set(name, text);
    },
    drop: (name) => {
      known.delete(name);
    },
  };
}

export function keeper(): Platform['kept'] {
  const kept = new Map<string, string>();
  return {
    put: (name, text) => {
      kept.set(name, text);
    },
    take: (name) => {
      const text = kept.get(name) ?? null;
      kept.delete(name);
      return text;
    },
  };
}

function next(answer: unknown): unknown {
  return Array.isArray(answer) ? (answer.length > 1 ? answer.shift() : answer[0]) : answer;
}

function reply(answer: unknown): Promise<Response> {
  if (answer === LOST) {
    return Promise.reject(new TypeError('lost'));
  }
  if (answer === NEVER) {
    return new Promise(() => undefined);
  }
  if (answer instanceof Promise) {
    return answer.then(reply);
  }
  return Promise.resolve(answer instanceof Response ? answer.clone() : Response.json(answer));
}

/** What a test says for an address, or for the path of it. */
const answerAt = (all: Answers, at: string): unknown =>
  all[at] ?? all[at.split('?')[0] ?? ''] ?? refused('not_found');

/** A made-up server, and what it is sent. `onRead` is told each path that is read. */
export function server(
  all: Answers,
  onRead?: (path: string) => void,
): { readonly send: typeof fetch; readonly sent: Sent[] } {
  const sent: Sent[] = [];
  const send = (path: RequestInfo | URL, request?: RequestInit): Promise<Response> => {
    const at = typeof path === 'string' ? path : '';
    const isQuiet = BY_THEMSELVES.some((one) => one === at) && !(at in all);
    const isPost = request?.method === 'POST';
    if (isPost && !isQuiet) {
      const input: unknown = JSON.parse(typeof request.body === 'string' ? request.body : 'null');
      sent.push({ path: at, input, key: new Headers(request.headers).get('Idempotency-Key') });
    }
    if (!isPost) {
      onRead?.(at);
    }
    return reply(isQuiet ? { version: 1 } : next(answerAt(all, at)));
  };
  return { send, sent };
}

/** Shows the screen at an address, before a server that says what the test wants. */
export function open(
  address: string,
  answers: Answers,
  {
    language = 'en',
    onRead,
    ...platform
  }: { language?: AppLanguage; onRead?: (path: string) => void } & Partial<Platform> = {},
): Sent[] {
  const all: Answers = {
    '/api/instance': harbour,
    '/api/v1/me': refused('needs_sign_in'),
    '/api/v1/auth/passkeys': { items: [] },
    '/api/v1/auth/emails': { items: [], services: [] },
    '/api/v1/accounts/one': {
      person_id: 'per_1',
      emails: [],
      has_password: false,
      second_ways: [],
      services: [],
      sessions: { items: [], sites: [] },
      last_seen_at: null,
      blocked: null,
      may_change: true,
    },
    '/api/v1/browsers': { clients: 'warn', items: [] },
    '/api/v1/change-sets': { items: [] },
    '/api/v1/outages': { items: [] },
    '/api/v1/started': { items: [] },
    '/api/v1/me/bills': { items: [] },
    '/api/v1/me/photos': { items: [] },
    '/api/v1/me/memberships': { items: [] },
    '/api/v1/me/consents': {
      marketing_email: 'unknown',
      evidence: null,
      at: null,
      comes_back_since: null,
      no_we_miss_you: null,
    },
    '/api/v1/me/texts': {
      offered: false,
      phone: null,
      wanted: false,
      stopped: false,
    },
    '/api/v1/people/consents': {
      marketing_email: 'unknown',
      evidence: null,
      at: null,
      comes_back_since: null,
      no_we_miss_you: null,
    },
    '/api/v1/people/answers': { items: [] },
    '/api/v1/me/passes': { items: [] },
    '/api/v1/me/credit': { items: [] },
    '/api/v1/me/referrals': { code: null, link: null, items: [] },
    '/api/v1/me/orders': { items: [] },
    '/api/v1/people/credit': { items: [] },
    '/api/v1/payment-methods': { items: [] },
    '/api/v1/auth/sessions': { items: [], sites: [] },
    '/api/v1/agents/grants': {
      items: [],
      scopes: [],
      address: 'https://studio.example/mcp',
    },
    ...answers,
  };
  const { send, sent } = server(all, onRead);
  const history = createMemoryHistory({ initialEntries: [address] });
  render(
    <App send={send} language={language} platform={{ ...device, ...platform }} history={history} />,
  );
  return sent;
}

export async function type(label: string, text: string): Promise<void> {
  const field = await screen.findByLabelText(label);
  // As a browser does it: one while someone types, and one when they are done.
  fireEvent.input(field, { target: { value: text } });
  fireEvent.change(field, { target: { value: text } });
}

export async function press(name: string | RegExp): Promise<void> {
  fireEvent.click(await screen.findByRole('button', { name }));
}

export const alertText = async (): Promise<string | null> =>
  (await screen.findByRole('alert')).textContent;

/** Goes on with the next step of a long form. */
export async function goOn(step: number): Promise<void> {
  await press('Next');
  await screen.findByRole('heading', { name: new RegExp(`^Step ${step} of `) });
}

/** The same, where the page behind a dialog has a button of that name too. */
export async function pressLast(name: string): Promise<void> {
  const last = (await screen.findAllByRole('button', { name })).at(-1);
  if (last !== undefined) {
    fireEvent.click(last);
  }
}
