import type { Schemas } from '../api/client.ts';

type FlagValue = Schemas['FlagValue'];
type Environment = Schemas['Environment'];

/** What the page around it can do. Without a browser, as in a build, only some of it. */
export interface Around {
  /** The instance that this script came from. */
  readonly origin: string;
  readonly send: typeof fetch;
  /** What this browser keeps for the next page. It may refuse. */
  readonly kept: { readonly take: () => string | null; readonly put: (text: string) => void };
  readonly now: () => number;
  readonly makeId: () => string;
  /** Calls back after this time, and again after each such time if it `repeats`. Answers how to stop it. */
  readonly after: (milliseconds: number, call: () => void, repeats?: boolean) => () => void;
  /** Calls back when the visitor leaves the page or looks away from it. Answers how to stop it. */
  readonly onLeave: (call: () => void) => () => void;
}

/** More about a visitor by kind, such as `{ visitor: { country: 'US' } }`. Nothing personal. */
export type Who = Readonly<Record<string, Readonly<Record<string, unknown>>>>;

export interface Asking {
  /** The keys of the flags that the page uses. */
  readonly flags: readonly string[];
  /**
   * A random id of the site's own for this browser. Without one, nobody is drawn and nothing is kept
   * in the browser, for someone who did not agree to that.
   */
  readonly visitor?: string | undefined;
  readonly who?: Who | undefined;
  readonly environment?: Environment | undefined;
  /** The site session of someone who signed in, if there is one now. */
  readonly token?: (() => string | null | undefined) | undefined;
  /** The page waits this long at most, in milliseconds. */
  readonly wait?: number | undefined;
  /** Asks again after this many seconds. 0 for never. */
  readonly every?: number | undefined;
}

export interface Flags {
  /** Once there is an answer, or it takes too long. It never fails. */
  readonly ready: Promise<void>;
  /** What the flag gives, or what the page has: without an answer, or if that is of another kind. */
  value: <T>(flag: string, otherwise: T) => T;
  /** The key of the variation. `undefined` where the page uses what it has. */
  variation: (flag: string) => string | undefined;
  /** What the flag gives is on the screen. Tests count from then on. */
  shown: (flag: string) => void;
  /** The visitor did something, such as `trial-form-sent`. Amounts are whole: cents, milliseconds. */
  track: (event: string, amount?: number) => void;
  /** Calls back when a flag gives something else than before. Answers how to stop that. */
  onChange: (call: () => void) => () => void;
  /** Someone signed in or out, or more is known of them. What is not named here stays as it was. */
  change: (asking: Pick<Asking, 'visitor' | 'who'>) => Promise<void>;
  /** Stops asking. */
  close: () => void;
}

const WAIT = 800;
/** After that the answer helps nobody on this page. */
const GIVES_UP = 10_000;
const EVERY = 300;
const LEAST_EVERY = 30;
/** What is kept for the next page is as old as this at most. */
const KEPT_FOR = 86_400_000;
/** Pages of one site can ask for different flags. */
const MOST_KEPT = 5;

type Values = Readonly<Record<string, FlagValue>>;

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

const isFlagValue = (value: unknown): value is FlagValue =>
  isRecord(value) && typeof value['variation'] === 'string' && 'value' in value;

const readValues = (value: unknown): Values | undefined => {
  const all = isRecord(value) ? value['flags'] : undefined;
  if (!isRecord(all)) {
    return undefined;
  }
  return Object.fromEntries(
    Object.entries(all).filter((one): one is [string, FlagValue] => isFlagValue(one[1])),
  );
};

/** A flag that gives a text where the page needs a number would break it. */
const isLike = <T>(value: unknown, otherwise: T): value is T =>
  otherwise === null ||
  otherwise === undefined ||
  (typeof value === typeof otherwise &&
    value !== null &&
    Array.isArray(value) === Array.isArray(otherwise));

function parsed(text: string | null): unknown {
  try {
    return text === null ? undefined : JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** Asks what the flags give this visitor, and tells the studio what became of it. */
class Client implements Flags {
  readonly ready: Promise<void>;
  readonly #around: Around;
  #asking: Asking;
  #values: Values = {};
  /** Counts the questions, so that a slow answer to an older one changes nothing. */
  #asked = 0;
  readonly #listeners = new Set<() => void>();
  /** By flag and variation, since it was last said. */
  #counts: Record<string, Record<string, number>> = {};
  /** The variation of each flag that was last on the screen. */
  readonly #onScreen = new Map<string, string>();
  /** What was said to be seen, and whether that has arrived. */
  readonly #seen = new Map<string, Promise<void>>();
  /** Counts how often it was told more about the visitor. */
  #changes = 0;
  #isClosed = false;
  readonly #ends: (() => void)[] = [];

  constructor(asking: Asking, around: Around) {
    this.#asking = asking;
    this.#around = around;
    const kept = this.#kept();
    if (kept !== undefined) {
      this.#values = kept;
    }
    const answer = this.#ask();
    this.ready = kept === undefined ? this.#atMost(answer) : Promise.resolve();
    this.#ends.push(
      around.onLeave(() => {
        this.#sayCounts();
      }),
    );
    const every = asking.every ?? EVERY;
    if (every > 0) {
      const again = () => {
        void this.#ask();
      };
      this.#ends.push(around.after(Math.max(every, LEAST_EVERY) * 1_000, again, true));
    }
  }

  value<T>(flag: string, otherwise: T): T {
    const value = this.#values[flag]?.value;
    return value !== undefined && isLike(value, otherwise) ? value : otherwise;
  }

  variation(flag: string): string | undefined {
    return this.#values[flag]?.variation;
  }

  shown(flag: string): void {
    const given = this.#values[flag];
    if (given === undefined) {
      return;
    }
    const { variation } = given;
    const counts = (this.#counts[flag] ??= {});
    counts[variation] = (counts[variation] ?? 0) + 1;
    this.#onScreen.set(flag, variation);
    this.#saySeen(given);
  }

  /** Once, and again after someone signed in: only then what they buy and book counts too. */
  #saySeen({ variation, flag_test_id }: FlagValue): void {
    const { visitor, who } = this.#asking;
    const key = JSON.stringify([this.#changes, flag_test_id, variation, visitor]);
    if (typeof flag_test_id === 'string' && !this.#seen.has(key)) {
      const seen = { flag_test_id, variation, visitor: visitor ?? null, who: who ?? null };
      this.#seen.set(key, this.#tell('seen', seen));
    }
  }

  track(event: string, amount?: number): void {
    const { visitor } = this.#asking;
    const event_id = this.#around.makeId();
    const happened = { event_id, event, amount: amount ?? null, visitor: visitor ?? null };
    // What nobody is known to have seen counts for no test, so that has to arrive first.
    void Promise.all(this.#seen.values()).then(() => this.#tell('track', happened));
  }

  onChange(call: () => void): () => void {
    this.#listeners.add(call);
    return () => {
      this.#listeners.delete(call);
    };
  }

  change(asking: Pick<Asking, 'visitor' | 'who'>): Promise<void> {
    if (this.#isClosed) {
      return Promise.resolve();
    }
    this.#asking = { ...this.#asking, ...asking };
    this.#changes += 1;
    return this.#atMost(this.#ask());
  }

  close(): void {
    this.#sayCounts();
    for (const end of this.#ends.splice(0)) {
      end();
    }
    this.#listeners.clear();
    this.#asked += 1;
    this.#isClosed = true;
  }

  #query(): string {
    const { flags, visitor, who, environment } = this.#asking;
    const query = new URLSearchParams({ flags: flags.join(',') });
    if (visitor !== undefined) {
      query.set('visitor', visitor);
    }
    if (who !== undefined) {
      query.set('who', JSON.stringify(who));
    }
    if (environment !== undefined) {
      query.set('environment', environment);
    }
    return query.toString();
  }

  /** What someone got who was signed in is not for whoever comes after them. */
  #question(): string {
    return `${this.#token() === undefined ? '' : 'signed-in&'}${this.#query()}`;
  }

  /** The answers to earlier questions that are not too old. */
  #allKept(): readonly (readonly [question: string, answer: unknown])[] {
    const all = parsed(this.#around.kept.take());
    const now = this.#around.now();
    return Object.entries(isRecord(all) ? all : {}).filter(([, one]) => {
      const age = isRecord(one) && typeof one['at'] === 'number' ? now - one['at'] : -1;
      return age >= 0 && age < KEPT_FOR;
    });
  }

  #kept(): Values | undefined {
    if (this.#asking.visitor === undefined) {
      return undefined;
    }
    const question = this.#question();
    return readValues(this.#allKept().find(([one]) => one === question)?.[1]);
  }

  #keep(question: string, flags: Values): void {
    const others = this.#allKept().filter(([one]) => one !== question);
    const all = [...others, [question, { at: this.#around.now(), flags }] as const];
    this.#around.kept.put(JSON.stringify(Object.fromEntries(all.slice(-MOST_KEPT))));
  }

  #atMost(answer: Promise<void>): Promise<void> {
    return new Promise((resolve) => {
      const stop = this.#around.after(this.#asking.wait ?? WAIT, resolve);
      void answer.then(() => {
        stop();
        resolve();
      });
    });
  }

  /** It is the site's own code, so it can fail. */
  #token(): string | undefined {
    try {
      const token = this.#asking.token?.();
      return typeof token === 'string' && token !== '' ? token : undefined;
    } catch {
      return undefined;
    }
  }

  #heads(): Record<string, string> {
    const token = this.#token();
    return token === undefined ? {} : { Authorization: `Bearer ${token}` };
  }

  /** Whatever goes wrong, the page keeps what it has. */
  async #ask(): Promise<void> {
    this.#asked += 1;
    const asked = this.#asked;
    const query = this.#query();
    const question = this.#question();
    const giving = new AbortController();
    const stop = this.#around.after(GIVES_UP, () => {
      giving.abort();
    });
    try {
      const response = await this.#around.send(
        `${this.#around.origin}/api/v1/flags/evaluate?${query}`,
        { headers: this.#heads(), signal: giving.signal, credentials: 'omit' },
      );
      const values = response.ok ? readValues(await response.json()) : undefined;
      if (values !== undefined && asked === this.#asked) {
        this.#take(values, question);
      }
    } catch {
      // Such as no connection.
    } finally {
      stop();
    }
  }

  #take(values: Values, question: string): void {
    const before = this.#values;
    this.#values = values;
    if (this.#asking.visitor !== undefined) {
      this.#keep(question, values);
    }
    for (const [flag, variation] of this.#onScreen) {
      const given = values[flag];
      if (given?.variation === variation) {
        this.#saySeen(given);
      }
    }
    const flags = this.#asking.flags;
    const isOther = flags.some(
      (flag) => JSON.stringify(before[flag]?.value) !== JSON.stringify(values[flag]?.value),
    );
    if (isOther) {
      for (const call of this.#listeners) {
        call();
      }
    }
  }

  #sayCounts(): void {
    const shown = this.#counts;
    if (Object.keys(shown).length > 0) {
      this.#counts = {};
      const environment = this.#asking.environment ?? 'live';
      void this.#tell('shown', { environment, shown });
    }
  }

  /** Goes on when the visitor leaves the page. Tried twice, and the server counts it once. */
  async #tell(what: 'seen' | 'track' | 'shown', body: object): Promise<void> {
    const once = this.#around.makeId();
    const request: RequestInit = {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Idempotency-Key': once,
        ...this.#heads(),
      },
      body: JSON.stringify(body),
      keepalive: true,
      credentials: 'omit',
    };
    const send = () => this.#around.send(`${this.#around.origin}/api/v1/flags/${what}`, request);
    try {
      await send();
    } catch {
      // How often a flag was shown has no id of its own, so it is not said twice.
      if (what !== 'shown') {
        await send().catch(() => undefined);
      }
    }
  }
}

export const openFlags = (asking: Asking, around: Around): Flags => new Client(asking, around);
