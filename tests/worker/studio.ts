import { createHmac } from 'node:crypto';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { expect } from 'vitest';
import { SETUP_CODE } from './server.ts';

/** Reads a field of an answer. */
export const at = (answer: unknown, path: readonly (string | number)[]): unknown =>
  path.reduce<unknown>(
    (part, step) => (part instanceof Object ? Reflect.get(part, step) : undefined),
    answer,
  );

export function textAt(answer: unknown, ...path: readonly (string | number)[]): string {
  const value = at(answer, path);
  if (typeof value !== 'string') {
    throw new Error(`no text at ${path.join('.')} of ${JSON.stringify(answer)}`);
  }
  return value;
}

export function numberAt(answer: unknown, ...path: readonly (string | number)[]): number {
  const value = at(answer, path);
  if (typeof value !== 'number') {
    throw new Error(`no number at ${path.join('.')} of ${JSON.stringify(answer)}`);
  }
  return value;
}

/** What an authenticator app shows now, or this many codes later (RFC 6238). */
export function codeNow(secret: string, later = 0): string {
  const letters = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  const bits = Array.from(secret.replace(/\W/g, ''), (letter) =>
    letters.indexOf(letter).toString(2).padStart(5, '0'),
  );
  const bytes = bits.join('').match(/.{8}/g) ?? [];
  const step = Buffer.alloc(8);
  const now = Math.floor((performance.timeOrigin + performance.now()) / 30_000);
  step.writeBigUInt64BE(BigInt(now + later));
  const key = Buffer.from(bytes.map((byte) => Number.parseInt(byte, 2)));
  const mac = createHmac('sha1', key).update(step).digest();
  const number = mac.readUInt32BE((mac.at(-1) ?? 0) % 16) % 2 ** 31;
  return String(number % 1_000_000).padStart(6, '0');
}

interface Answer {
  readonly status: number;
  readonly headers: { get(name: string): string | null };
  json(): Promise<unknown>;
}

/** A running instance: that of the tests, or one on its own. */
export interface Reachable {
  listen(): Promise<{ url: URL }>;
  fetch(
    path: string,
    asked?: {
      method?: string;
      headers?: Record<string, string>;
      body?: string | Uint8Array<ArrayBuffer>;
      redirect?: 'manual' | 'follow';
    },
  ): Promise<Answer>;
}

export interface Owner {
  readonly origin: string;
  /** That of the owner's browser. */
  readonly cookie: () => string;
  /** Reads as the owner does in a browser. */
  readonly get: (path: string) => Promise<unknown>;
  readonly post: (path: string, input: object) => Promise<unknown>;
  readonly secret: string;
  readonly recovery_codes: readonly string[];
  /** What the owner's authenticator app shows next. The one of now may be used up. */
  readonly nextCode: () => string;
}

/** The texts of a list, and nothing where there is none. */
export const texts = (value: unknown): string[] =>
  Array.isArray(value) ? value.filter((one): one is string => typeof one === 'string') : [];

/** A new studio, with its owner signed in by all that serious steps ask for. */
export async function openStudio(server: Reachable, code = SETUP_CODE): Promise<Owner> {
  const { origin } = (await server.listen()).url;
  let presses = 0;
  let cookie = '';
  const read = async (response: Answer): Promise<unknown> => {
    const answer: unknown = await response.json();
    if (response.status !== 200) {
      throw new Error(JSON.stringify(answer));
    }
    cookie = response.headers.get('Set-Cookie')?.split(';')[0] ?? cookie;
    return answer;
  };
  const get = async (path: string) => read(await server.fetch(path, { headers: { cookie } }));
  const post = async (path: string, input: object) => {
    presses += 1;
    const key = `press-number-${String(presses).padStart(5, '0')}`;
    const headers = { cookie, Origin: origin, 'Idempotency-Key': key };
    const body = JSON.stringify(input);
    return read(await server.fetch(path, { method: 'POST', headers, body }));
  };
  await post('/api/v1/set-up', {
    code,
    owner: { given_name: 'Ana', family_name: 'Diaz', email: 'ana@example.com' },
    company_name: 'Harbour Yoga',
    studio_name: null,
    studio_style: 'classes',
    language: 'en',
    time_zone: 'America/New_York',
    currency: 'USD',
  });
  const app = await post('/api/v1/auth/authenticator/start', {});
  const secret = textAt(app, 'secret');
  const confirmed = await post('/api/v1/auth/authenticator/confirm', {
    code: codeNow(secret),
  });
  const recovery_codes = texts(at(confirmed, ['codes']));
  const nextCode = (): string => codeNow(secret, 1);
  return { origin, cookie: () => cookie, get, post, nextCode, secret, recovery_codes };
}

/** The local runtime writes the text of each email, and what is attached, to files. All of them since `since`. */
export function mailSince(since: number, ending: string): string {
  return mailsSince(since, ending).join('\n');
}

/**
 * Waits for the email that has these words, and takes the code out of that one. Test files run side
 * by side and share the folder, so the newest email can be of another.
 */
export async function codeInMail(since: number, words: string): Promise<string> {
  const own = () => mailsSince(since, '.txt').find((mail) => mail.includes(words)) ?? '';
  await expect.poll(own, { timeout: 20_000 }).toMatch(/\b\d{4} \d{4}\b/);
  return /\b\d{4} \d{4}\b/.exec(own())?.[0] ?? '';
}

/** The newest comes first. */
function mailsSince(since: number, ending: string): string[] {
  const folder = '.wrangler/tmp/email';
  const files = readdirSync(folder, { recursive: true, encoding: 'utf8' })
    .filter((path) => path.endsWith(ending))
    .map((path) => join(folder, path))
    .map((path) => ({ path, at: statSync(path).mtimeMs }))
    .filter(({ at }) => at >= since)
    .toSorted((a, b) => b.at - a.at);
  return files.map(({ path }) => readFileSync(path, 'utf8'));
}

/** A class in three days for this many people, and the studio it is in. */
export async function classFor(
  owner: Owner,
  capacity: number,
): Promise<{ studio_id: string; session_id: string }> {
  const studio_id = textAt(await owner.get('/api/v1/places'), 'items', 0, 'studio', 'studio_id');
  const service = await owner.post('/api/v1/services/create', {
    kind: 'class',
    copy: { en: { name: 'Morning flow', summary: '', description: '' } },
    minutes: 60,
    default_capacity: capacity,
    delivery: 'in_person',
  });
  const plan = { time: '09:30', minutes: 60, capacity, online_capacity: 0 };
  const made = await owner.post('/api/v1/sessions/create', {
    studio_id,
    service_id: textAt(service, 'service_id'),
    day: new Date(performance.timeOrigin + 3 * 86_400_000).toISOString().slice(0, 10),
    plan: { ...plan, room_id: null, instructor_id: null },
  });
  return { studio_id, session_id: textAt(made, 'session_id') };
}

/** Calls a tool of the MCP server with a program's token. */
export function mcp(
  server: Reachable,
  token: string,
  asked: { name: string; input: object; ip?: string },
) {
  const headers: Record<string, string> = {
    Authorization: `Bearer ${token}`,
    'MCP-Protocol-Version': '2026-07-28',
    'Mcp-Method': 'tools/call',
    'Mcp-Name': asked.name,
  };
  if (asked.ip !== undefined) {
    headers['CF-Connecting-IP'] = asked.ip;
  }
  return server.fetch('/mcp', {
    method: 'POST',
    headers,
    body: JSON.stringify({
      jsonrpc: '2.0',
      id: 1,
      method: 'tools/call',
      params: {
        name: asked.name,
        arguments: asked.input,
        _meta: {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientCapabilities': {},
        },
      },
    }),
  });
}
