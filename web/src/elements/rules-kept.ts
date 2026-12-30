import type { Schemas } from '../api/client.ts';
import { drawer, type Known } from './decide-flags.ts';
import type { Around } from './flags.ts';

export type Rules = Schemas['FlagRules'];

export interface Ready {
  readonly rules: Rules;
  readonly settings: Known['flags'];
  readonly draw: Known['draw'];
}

export interface AroundRules extends Pick<Around, 'now' | 'after'> {
  /** Asks the instance for the rules. */
  readonly ask: (signal: AbortSignal) => Promise<Response>;
  /** For whoever looks after the website. */
  readonly warn: (text: string) => void;
}

/** Waits this long at most. Answers whether the work was done by then. */
export function within(
  { after }: Pick<Around, 'after'>,
  milliseconds: number,
  work: Promise<unknown>,
): Promise<boolean> {
  if (milliseconds <= 0) {
    work.catch(() => undefined);
    return Promise.resolve(false);
  }
  return new Promise((resolve) => {
    const stop = after(milliseconds, () => {
      resolve(false);
    });
    const end = () => {
      stop();
      resolve(true);
    };
    work.then(end, end);
  });
}

const GIVES_UP = 5_000;
/** After a question that failed, so that an instance in trouble does not get more of them. */
const RESTS = 5_000;

const isRules = (value: unknown): value is Rules =>
  typeof value === 'object' &&
  value !== null &&
  'draw_key' in value &&
  'flags' in value &&
  'asks' in value &&
  'segments' in value;

async function prepared(rules: Rules): Promise<Ready> {
  const all = Object.entries(rules.flags);
  const settings = Object.fromEntries(all.map(([key, { setting }]) => [key, setting]));
  return { rules, settings, draw: await drawer(rules.draw_key) };
}

/** What the answer says is wrong, such as `site_key_over`. */
async function wrongIn(response: Response): Promise<string> {
  const said: unknown = await response.json().catch(() => undefined);
  const has = typeof said === 'object' && said !== null && 'code' in said ? said.code : '';
  return `${response.status.toString()} ${typeof has === 'string' ? has : ''}`.trim();
}

/** The rules of the flags. Whatever goes wrong, those that it has stay. */
export class RulesKept {
  readonly #around: AroundRules;
  readonly #every: number;
  #ready: Ready | undefined;
  #got = -Infinity;
  #failed = -Infinity;
  /** What was last warned of, so that it is said once. */
  #wrong = '';
  /** The question that is on its way, and since when. */
  #open: { readonly since: number; readonly answer: Promise<void> } | undefined;

  constructor(around: AroundRules, every: number) {
    this.#around = around;
    this.#every = every;
  }

  /**
   * The rules, not much older than they should be. It waits this long at most, and only for a
   * question that just began: behind one that takes long nobody waits any more.
   */
  async get(patience: number, later: (work: Promise<unknown>) => void): Promise<Ready | undefined> {
    const now = this.#around.now();
    const age = now - this.#got;
    if (age >= this.#every && now - this.#failed >= RESTS) {
      const { since, answer } = this.#ask(now);
      later(answer);
      if (age >= 2 * this.#every) {
        await within(this.#around, since + patience - now, answer);
      }
    }
    return this.#ready;
  }

  /** One question for all who wait. One that got lost with its visitor is asked again. */
  #ask(now: number) {
    if (this.#open === undefined || now - this.#open.since > GIVES_UP) {
      const answer = this.#load().then((wrong) => {
        this.#open = undefined;
        this.#failed = wrong === '' ? -Infinity : this.#around.now();
        if (wrong !== '' && wrong !== this.#wrong) {
          this.#around.warn(
            `Openmind: no new rules for the flags (${wrong}). They stay as they were.`,
          );
        }
        this.#wrong = wrong;
      });
      this.#open = { since: now, answer };
    }
    return this.#open;
  }

  /** What went wrong, or nothing. */
  async #load(): Promise<string> {
    const giving = new AbortController();
    const stop = this.#around.after(GIVES_UP, () => {
      giving.abort();
    });
    try {
      const response = await this.#around.ask(giving.signal);
      if (!response.ok) {
        return await wrongIn(response);
      }
      const rules: unknown = await response.json();
      if (!isRules(rules)) {
        return 'an answer that is none';
      }
      this.#ready = await prepared(rules);
      this.#got = this.#around.now();
      return '';
    } catch {
      return 'no answer';
    } finally {
      stop();
    }
  }
}
