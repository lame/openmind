import type { Keep } from './keep.ts';

export interface Heard {
  readonly path: string;
  readonly input: unknown;
  readonly token: string | null;
  readonly key: string | null;
  readonly credentials: RequestCredentials | undefined;
}
/** `null`: the answer is lost on the way. */
type Answer = Readonly<Record<string, unknown>> | null;
type Answers = Readonly<Record<string, Answer | ((heard: Heard) => Answer)>>;

const bodyOf = ({ body }: RequestInit): unknown =>
  typeof body === 'string' ? JSON.parse(body) : undefined;

/** An answer that is a problem, with this code. */
export const problem = (code: string, params: Readonly<Record<string, string>> = {}) => ({
  code,
  status: 400,
  reference: 'req_1',
  params,
});

/** A made-up Openmind. What it is not told to answer is not found. */
export function madeUp(answers: Answers) {
  const heard: Heard[] = [];
  const fetch = (address: string | URL | Request, request: RequestInit = {}): Promise<Response> => {
    const { pathname, search } = new URL(address instanceof Request ? address.url : address);
    const headers = new Headers(request.headers);
    const asked: Heard = {
      path: pathname + search,
      input: bodyOf(request),
      token: headers.get('Authorization'),
      key: headers.get('Idempotency-Key'),
      credentials: request.credentials,
    };
    heard.push(asked);
    const known = pathname in answers ? answers[pathname] : problem('not_found');
    const answer = typeof known === 'function' ? known(asked) : known;
    if (!answer) {
      return Promise.reject(new TypeError('Failed to fetch'));
    }
    return Promise.resolve(Response.json(answer, { status: 'reference' in answer ? 400 : 200 }));
  };
  return { fetch, heard };
}

export function keep(): Keep & { readonly all: ReadonlyMap<string, string> } {
  const all = new Map<string, string>();
  return {
    all,
    getItem: (name) => all.get(name) ?? null,
    setItem: (name, text) => {
      all.set(name, text);
    },
    removeItem: (name) => {
      all.delete(name);
    },
  };
}
