import type { Schemas } from '../api/client.ts';
import type { Who } from './clause.ts';
import { Deciding } from './decide-flags.ts';
import { type Around, type Asking, type Flags, openFlags } from './flags.ts';
import { type AroundRules, type Ready, RulesKept, within } from './rules-kept.ts';

type FlagValue = Schemas['FlagValue'];
type Values = Record<string, FlagValue>;

export interface ServerAsking {
  /** The address of the instance, such as `https://book.example.com`. */
  readonly instance: string;
  /** The address of the website, as it stands in the settings of the studio. */
  readonly site: string;
  /** The key of the website's server. It never goes to a page. */
  readonly key: string;
  readonly environment?: Schemas['Environment'] | undefined;
  /** Asks for the rules again when they are older than this many seconds. 30 without it, 10 at least. */
  readonly every?: number | undefined;
}

/** One visitor of the website. */
export interface Asker extends Pick<Asking, 'flags' | 'visitor' | 'who' | 'token' | 'wait'> {
  /** The visitor's own network address, without a port, so that our limits count them and not the server. */
  readonly network: string;
  /** Gets what still runs after the answer went out, such as for `waitUntil` where a server sleeps. */
  readonly later?: ((work: Promise<unknown>) => void) | undefined;
}

export interface FlagRules {
  /**
   * What the flags give this visitor. Close it at the end of the request, so that it says what was
   * shown. Whoever comes first waits for the rules, and so does the next one after a long pause.
   */
  for: (asker: Asker) => Flags;
}

type AroundServer = Omit<Around, 'kept' | 'onLeave' | 'origin'> & Pick<AroundRules, 'warn'>;

const EVERY = 30;
const LEAST_EVERY = 10;
/** As `openFlags` has it. */
const WAIT = 800;
/** What the instance takes. It refuses the rest, so a test would never count such a visitor. */
const LONGEST_VISITOR = 64;
const LONGEST_WHO = 4_000;
const MOST_KINDS = 10;
const NOTHING_KEPT = { take: () => null, put: () => undefined };

const lengthOf = (text: string) => new TextEncoder().encode(text).length;
const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const isWho = (value: unknown): value is Who =>
  isRecord(value) &&
  Object.values(value).every(
    (traits) => isRecord(traits) && ['string', 'undefined'].includes(typeof traits['key']),
  );

/** Whom the instance would see, once all of it went there as text. `undefined` if it refused them. */
function seen({ visitor, who = {} }: Asker): Who | undefined {
  const text = JSON.stringify(who);
  const read: unknown = JSON.parse(text);
  const isLong = lengthOf(text) > LONGEST_WHO || Object.keys(who).length > MOST_KINDS;
  if (!isWho(read) || isLong) {
    return undefined;
  }
  // Who signed in is only for the instance to say.
  const known = Object.fromEntries(Object.entries(read).filter(([kind]) => kind !== 'person'));
  if (visitor === undefined) {
    return known;
  }
  const isTaken = visitor !== '' && lengthOf(visitor) <= LONGEST_VISITOR;
  return isTaken ? { ...known, visitor: { ...known['visitor'], key: visitor } } : undefined;
}

/** Those of the flags that can be decided here. */
async function decided(
  { rules, settings, draw }: Ready,
  who: Who,
  now: number,
  flags: Asker['flags'],
) {
  const deciding = new Deciding(who, { flags: settings, segments: rules.segments, draw, now });
  const given: Values = {};
  for (const flag of flags) {
    const about = Object.hasOwn(rules.flags, flag) ? rules.flags[flag] : undefined;
    const decision = about && (await deciding.decide(flag));
    if (about !== undefined && decision !== undefined) {
      const { variation, place, isCompared } = decision;
      const test = isCompared
        ? about.tests.find(({ rule = null }) => rule === place?.rule)
        : undefined;
      const value = about.values[variation];
      given[flag] = { variation, value, flag_test_id: test?.flag_test_id ?? null };
    }
  }
  return given;
}

class Server implements FlagRules {
  readonly #asking: ServerAsking;
  readonly #around: AroundServer;
  readonly #rules: RulesKept;

  constructor(asking: ServerAsking, around: AroundServer) {
    this.#asking = asking;
    this.#around = around;
    const { environment = 'live', instance, every = EVERY } = asking;
    const address = `${instance}/api/v1/flags/rules?environment=${environment}`;
    const ask = (signal: AbortSignal) => this.#send(address, { signal });
    const { now, after, warn } = around;
    this.#rules = new RulesKept({ now, after, warn, ask }, Math.max(every, LEAST_EVERY) * 1_000);
  }

  for(asker: Asker): Flags {
    const send: typeof fetch = async (address, request = {}) => {
      if (request.method === undefined) {
        const ask = (flags: string) => {
          const url = new URL(address instanceof Request ? address.url : address);
          url.searchParams.set('flags', flags);
          return this.#send(url, request, asker.network);
        };
        return Response.json({ flags: await this.#given(asker, ask) });
      }
      const sent = this.#send(address, request, asker.network);
      asker.later?.(sent.catch(() => undefined));
      return sent;
    };
    const { environment, instance: origin } = this.#asking;
    const onLeave = () => () => undefined;
    const around = { ...this.#around, origin, send, kept: NOTHING_KEPT, onLeave };
    return openFlags({ ...asker, environment, every: 0 }, around);
  }

  /** What can be said before the visitor's page stops waiting. */
  async #given(asker: Asker, ask: (flags: string) => Promise<Response>): Promise<Values> {
    // The rest of the time is for deciding.
    const until = this.#around.now() + (asker.wait ?? WAIT) * 0.75;
    const left = () => until - this.#around.now();
    const who = seen(asker);
    const ready = await this.#rules.get(left(), asker.later ?? (() => undefined));
    if (who === undefined || ready === undefined) {
      return {};
    }
    const given = await decided(ready, who, this.#around.now(), asker.flags);
    const asks = asker.flags.filter((flag) => ready.rules.asks.includes(flag));
    if (asks.length > 0 && left() > 0) {
      const answer = ask(asks.join(',')).then(async (response) => {
        const said: unknown = response.ok ? await response.json() : undefined;
        // `openFlags` looks at each of them.
        Object.assign(given, isRecord(said) ? said['flags'] : undefined);
      });
      await within(this.#around, left(), answer);
    }
    return { ...given };
  }

  /** As the server of the website, for this visitor. */
  #send(address: string | URL | Request, request: RequestInit = {}, network?: string) {
    const heads = new Headers(request.headers);
    heads.set('Openmind-Site-Key', this.#asking.key);
    heads.set('Origin', this.#asking.site);
    if (network !== undefined) {
      heads.set('Openmind-Visitor', network);
    }
    return this.#around.send(address, { ...request, headers: heads });
  }
}

export const openFlagRules = (asking: ServerAsking, around: AroundServer): FlagRules =>
  new Server(asking, around);
