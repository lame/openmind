import {
  type ActAnswer,
  type ActInput,
  type ActPath,
  type Around,
  type Caller,
  caller,
  isProblemOf,
  type Page,
  type Outcome,
  type ReadAnswer,
  type ReadInput,
  type ReadPath,
} from './calls.ts';
import { careful, type Keep } from './keep.ts';
import { type SignIn, signIn } from './sign-in.ts';
import { type Tokens, tokens } from './tokens.ts';

export interface Options extends Partial<Around> {
  /** Where the sign-in is kept for this tab. Without it, `sessionStorage`. */
  readonly tab?: Keep;
  /** Where a page sees at the next visit that a sign-in can be renewed. `localStorage`. */
  readonly browser?: Keep;
}

export interface Studio {
  /** Short texts for this tab. */
  readonly tab: Keep;
  /** Of the studio's Openmind, such as `https://book.example.com`. */
  readonly address: string;
  readonly signIn: SignIn;
  readonly read: <Path extends ReadPath>(
    path: Path,
    ...input: ReadInput<Path>
  ) => Promise<Outcome<ReadAnswer<Path>>>;
  /**
   * `key` stands for one press of a button. Send the same one when you send the same thing again
   * after `offline`, and nothing happens twice. Without it, each call is a press of its own.
   */
  readonly act: <Path extends ActPath>(
    path: Path,
    input: ActInput<Path>,
    key?: string,
  ) => Promise<Outcome<ActAnswer<Path>>>;
}

/** What needs no sign-in goes without one, so that the browser need not ask us first. */
const FOR_ANYONE: readonly string[] = [
  '/api/instance',
  '/api/v1/studios',
  '/api/v1/services',
  '/api/v1/instructors',
  '/api/v1/schedule',
  '/api/v1/courses',
  '/api/v1/studios/booking-rules',
];
const isForAnyone = (path: string): boolean =>
  FOR_ANYONE.includes(path) || path.startsWith('/api/v1/public/');

/** Sends the token along, and once more with a new one if it was over. */
async function signed<T>(
  tokens: Tokens,
  ask: (token: string | undefined) => Promise<Outcome<T>>,
): Promise<Outcome<T>> {
  const first = await tokens.now();
  const outcome = await ask(first);
  if (first === undefined || !isProblemOf(outcome, 'needs_sign_in')) {
    return outcome;
  }
  const next = await tokens.afterRefusal(first);
  return next === undefined ? outcome : ask(next);
}

const browserPage: Page = {
  address: () => ('location' in globalThis ? globalThis.location.href : null),
  become: (address) => {
    globalThis.history.replaceState(globalThis.history.state, '', address);
  },
};

export function openmind(address: string, options: Options = {}): Studio {
  const { origin } = new URL(address);
  const around: Around = {
    // The browser wants `fetch` to be called on nothing else than the window.
    fetch: options.fetch ?? ((...asked) => globalThis.fetch(...asked)),
    now: options.now ?? (() => performance.timeOrigin + performance.now()),
    newKey: options.newKey ?? (() => crypto.randomUUID()),
    page: options.page ?? browserPage,
  };
  const { tab, browser } = options;
  const stores = {
    tab: careful(() => tab ?? globalThis.sessionStorage),
    browser: careful(() => browser ?? globalThis.localStorage),
  };
  const calls: Caller = caller(origin, around);
  const own = tokens(origin, calls, around, stores);
  return {
    address: origin,
    tab: stores.tab,
    signIn: signIn(origin, { calls, tokens: own, tab: stores.tab }, around),
    read: (path, ...[input]) =>
      isForAnyone(path)
        ? calls.read(path, input, {})
        : signed(own, (token) => calls.read(path, input, { token })),
    act: (path, input, key = around.newKey()) =>
      isForAnyone(path)
        ? calls.act(path, input, key, {})
        : signed(own, (token) => calls.act(path, input, key, { token })),
  };
}
