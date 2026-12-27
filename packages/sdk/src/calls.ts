import type { components, paths } from './generated.ts';

export type Schemas = components['schemas'];
export type Problem = Schemas['Problem'];

/** The answer to every call. Nothing throws for a failure we expect. */
export type Outcome<T> = { readonly type: 'ok'; readonly value: T } | Failure;
export type Failure =
  | { readonly type: 'problem'; readonly problem: Problem }
  /** No connection, or something in between answered with a page of its own. */
  | { readonly type: 'offline' }
  /**
   * For the builder: the studio has not written down this address of the website, so the browser
   * keeps our answer from the page. An owner adds it at `/settings/websites`.
   */
  | { readonly type: 'not_listed'; readonly origin: string | null };

type PathsWith<Method extends 'get' | 'post'> = {
  [Path in keyof paths]: paths[Path][Method] extends undefined ? never : Path;
}[keyof paths];
type AnswerOf<Operation> = Operation extends {
  responses: { 200: { content: { 'application/json': infer Answer } } };
}
  ? Answer
  : never;
type InputOf<Operation> = Operation extends {
  requestBody: { content: { 'application/json': infer Input } };
}
  ? Input
  : never;
type QueryOf<Operation> = Operation extends { parameters: { query: infer Input } }
  ? [input: Input]
  : Operation extends { parameters: { query?: infer Input } }
    ? [input?: Input]
    : never;

export type ReadPath = PathsWith<'get'>;
export type ReadInput<Path extends ReadPath> = QueryOf<paths[Path]['get']>;
export type ReadAnswer<Path extends ReadPath> = AnswerOf<paths[Path]['get']>;
export type ActPath = PathsWith<'post'>;
export type ActInput<Path extends ActPath> = InputOf<paths[Path]['post']>;
export type ActAnswer<Path extends ActPath> = AnswerOf<paths[Path]['post']>;

/** What the calls need from the browser or the server that they run in. */
export interface Around {
  readonly fetch: typeof fetch;
  /** Milliseconds since 1970. */
  readonly now: () => number;
  readonly newKey: () => string;
  readonly page: Page;
}

/** The page of the website. A server has none. */
export interface Page {
  readonly address: () => string | null;
  /** Changes the address without loading anything. */
  readonly become: (address: string) => void;
}

export interface Sent {
  readonly token?: string | undefined;
  /** Lets the browser add or keep the cookie that renews a sign-in. Only three calls take it. */
  readonly withCookie?: boolean;
}

/** Sends one request, and tells a wrong address of the website from a lost connection. */
export function caller(address: string, { fetch: send }: Pick<Around, 'fetch'>) {
  async function ask<T>(path: string, request: RequestInit): Promise<Outcome<T>> {
    try {
      const response = await send(`${address}${path}`, request);
      const body: unknown = await response.json();
      if (response.ok) {
        // eslint-disable-next-line @typescript-eslint/consistent-type-assertions -- the server's answers are made from the same list of types
        return { type: 'ok', value: body as T };
      }
      return isProblem(body) ? { type: 'problem', problem: body } : { type: 'offline' };
    } catch {
      return { type: 'offline' };
    }
  }

  const headersOf = ({ token }: Sent): Record<string, string> =>
    token === undefined ? {} : { Authorization: `Bearer ${token}` };
  const cookies = ({ withCookie = false }: Sent) =>
    withCookie ? ({ credentials: 'include' } as const) : ({ credentials: 'omit' } as const);

  /** A page that is not listed hears nothing at all from us, but for this one call. */
  async function explained<T>(outcome: Outcome<T>): Promise<Outcome<T>> {
    if (outcome.type !== 'offline') {
      return outcome;
    }
    const here = await ask<Schemas['SiteHere']>('/api/v1/public/sites/here', cookies({}));
    return here.type === 'ok' && !here.value.listed
      ? { type: 'not_listed', origin: here.value.origin ?? null }
      : outcome;
  }

  return {
    read: async <T>(path: string, input: object | undefined, sent: Sent): Promise<Outcome<T>> =>
      explained(
        await ask<T>(withInput(path, input), { headers: headersOf(sent), ...cookies(sent) }),
      ),
    act: async <T>(path: string, input: object, key: string, sent: Sent): Promise<Outcome<T>> =>
      explained(
        await ask<T>(path, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Idempotency-Key': key,
            ...headersOf(sent),
          },
          body: JSON.stringify(input),
          ...cookies(sent),
        }),
      ),
  };
}
export type Caller = ReturnType<typeof caller>;

/** Leaves out what has no value, as an address cannot say `null`. */
function withInput(path: string, input: object | undefined): string {
  const pairs = Object.entries(input ?? {}).filter(
    ([, value]) => value !== null && value !== undefined,
  );
  const query = new URLSearchParams(pairs.map(([name, value]) => [name, String(value)]));
  return pairs.length === 0 ? path : `${path}?${query.toString()}`;
}

function isProblem(body: unknown): body is Problem {
  return typeof body === 'object' && body !== null && 'code' in body && 'reference' in body;
}

export const isProblemOf = (outcome: Outcome<unknown>, code: Schemas['ProblemCode']): boolean =>
  outcome.type === 'problem' && outcome.problem.code === code;
