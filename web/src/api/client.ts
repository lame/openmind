import type { components, paths } from './generated.ts';

export type Schemas = components['schemas'];
export type Problem = Schemas['Problem'];
export type Instance = Schemas['Instance'];

/** The answer to every call. Nothing throws for a failure we expect. */
export type Outcome<T> = { readonly type: 'ok'; readonly value: T } | Failure;
export type Failure =
  { readonly type: 'problem'; readonly problem: Problem } | { readonly type: 'offline' };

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

/** What takes the bytes of a file, not JSON, and what it answers. */
export interface BytePaths {
  '/api/v1/marketing/media/file': Schemas['MediaInfo'];
  '/api/v1/marketing/media/small': Schemas['MediaInfo'];
  '/api/v1/marketing/media/clips/part': Schemas['Done'];
  '/api/v1/marketing/media/clips/finish': Schemas['MediaInfo'];
  '/api/v1/imports/files/part': Schemas['Done'];
  '/api/v1/people/photo': { readonly photo: string };
  '/api/v1/me/photo': { readonly photo: string };
  '/api/v1/people/forms/scan': { readonly form_answer_id: string; readonly pages: number };
}

export interface Api {
  read<Path extends ReadPath>(
    path: Path,
    ...input: ReadInput<Path>
  ): Promise<Outcome<ReadAnswer<Path>>>;
  /** `key` is made once for each press of a button, and sent again with each new try. */
  act<Path extends ActPath>(
    path: Path,
    input: ActInput<Path>,
    key: string,
  ): Promise<Outcome<ActAnswer<Path>>>;
  /** Sending the same bytes again does no harm, so it needs no key. */
  send<Path extends keyof BytePaths>(
    path: Path,
    about: Readonly<Record<string, string>>,
    bytes: Blob,
  ): Promise<Outcome<BytePaths[Path]>>;
  /** To the service that keeps the videos, with nothing that says who asks. `null` if it did not answer. */
  outside(address: string, request: RequestInit): Promise<Response | null>;
}

/** Calls the instance this page came from. */
export function connect(send: typeof fetch, onMoved?: (address: string) => void): Api {
  async function call<T>(path: string, request: RequestInit): Promise<Outcome<T>> {
    let response: Response;
    let body: unknown;
    try {
      response = await send(path, request);
      body = await response.json();
    } catch {
      // No connection, or something in between answered with a page of its own.
      return { type: 'offline' };
    }
    if (response.ok) {
      // eslint-disable-next-line @typescript-eslint/consistent-type-assertions -- the server's answers are made from the same list of types
      return { type: 'ok', value: body as T };
    }
    if (!isProblem(body)) {
      return { type: 'offline' };
    }
    const address = body.code === 'moved' ? body.params?.['address'] : undefined;
    if (typeof address === 'string') {
      onMoved?.(address);
    }
    return { type: 'problem', problem: body };
  }
  return {
    read: (path, ...[input]) =>
      call(withInput(path, input), { headers: { Accept: 'application/json' } }),
    act: (path, input, key) =>
      call(path, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'Idempotency-Key': key },
        body: JSON.stringify(input),
      }),
    send: (path, about, bytes) => call(withInput(path, about), { method: 'POST', body: bytes }),
    outside: async (address, request) => {
      try {
        return await send(address, {
          ...request,
          credentials: 'omit',
          referrerPolicy: 'no-referrer',
        });
      } catch {
        return null;
      }
    },
  };
}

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

/** Whether the studio stands still, so a thing that tries again fast should wait for a person. */
export const isMoving = (outcome: Outcome<unknown>): boolean =>
  outcome.type === 'problem' && outcome.problem.code === 'moving';

/** Whether the same may work in a moment, so what is on the screen may stay. */
export const isPassing = (outcome: Outcome<unknown>): boolean =>
  outcome.type === 'offline' ||
  (outcome.type === 'problem' &&
    ['service_unavailable', 'unavailable', 'too_many_requests', 'moving'].includes(
      outcome.problem.code,
    ));
