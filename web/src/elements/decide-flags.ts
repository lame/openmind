import type { Schemas } from '../api/client.ts';
import { find, fits, keyOf, type Who } from './clause.ts';

type Setting = Schemas['Setting'];
type Serve = Schemas['Serve'];
type By = Schemas['By'];
interface Segment {
  readonly rules: readonly Schemas['SegmentRule'][];
}

type Gradual = Extract<Serve, { type: 'gradual' }>;
type Shares = Extract<Serve, { type: 'split' }>['shares'];
type Clauses = readonly Schemas['Clause'][];

/**
 * The same decision as in `crates/core/src/flag/decide.rs`, for a server that has the rules. A test
 * compares the two for many visitors, so change both together.
 */
export interface Known {
  readonly flags: Readonly<Record<string, Setting>>;
  readonly segments: Readonly<Record<string, Segment>>;
  /** From 0 to 9,999, always the same for the same text. */
  readonly draw: (text: string) => Promise<number>;
  readonly now: number;
}

export interface Decision {
  readonly variation: string;
  /** The rule that decided, or everyone else. `null` where no place did. */
  readonly place: { readonly rule: string | null } | null;
  /** Whether a test there counts them. */
  readonly isCompared: boolean;
}

type Served = readonly [variation: string, isCompared: boolean];
const WHOLE = 10_000;
const MINUTE = 60_000;
/** How far flags and segments may point to each other. */
const DEEPEST = 40;

const timeOf = (text: string): number => new Date(text).getTime();

const endOf = ({ starts_at, steps }: Gradual): number =>
  steps.reduce((ends, { minutes }) => ends + minutes * MINUTE, timeOf(starts_at));

function reached({ held_at }: Gradual, now: number): number {
  return typeof held_at === 'string' ? Math.min(timeOf(held_at), now) : now;
}

/** The part that has the new variation at this moment. */
function shareAt(gradual: Gradual, now: number): number {
  const at = reached(gradual, now);
  let ends = timeOf(gradual.starts_at);
  if (at < ends) {
    return 0;
  }
  for (const step of gradual.steps) {
    ends += step.minutes * MINUTE;
    if (at < ends) {
      return step.share_bps;
    }
  }
  return WHOLE;
}

function split(shares: Shares, draw: number | undefined): string {
  let end = 0;
  const drawn = shares.find(({ share_bps }) => {
    end += share_bps;
    return draw !== undefined && draw < end;
  });
  return (drawn ?? shares[0])?.variation ?? '';
}

/** Those with the new variation are compared with as many who get it last. */
function changing(gradual: Gradual, draw: number | undefined, now: number): Served {
  const share = shareAt(gradual, now);
  const hasIt = draw === undefined ? reached(gradual, now) >= endOf(gradual) : draw < share;
  const isLike = draw !== undefined && share <= WHOLE - share && (hasIt || draw >= WHOLE - share);
  return [hasIt ? gradual.to : gradual.from, isLike];
}

/** As the instance reads it: a whole number of 64 bits, in the digits that JSON writes. */
function digitsOf(number: number): string | undefined {
  const digits = JSON.stringify(number);
  const whole = /^-?\d+$/.test(digits) ? BigInt(digits) : undefined;
  return whole !== undefined && whole >= -(2n ** 63n) && whole < 2n ** 64n ? digits : undefined;
}

/** Decides for one visitor. Each flag and each segment is looked at once. */
export class Deciding {
  readonly #who: Who;
  readonly #known: Known;
  readonly #flags = new Map<string, Decision | undefined>();
  readonly #segments = new Map<string, boolean>();
  #depth = 0;

  constructor(who: Who, known: Known) {
    this.#who = who;
    this.#known = known;
  }

  /** `undefined` for a flag that is not there. */
  async decide(flag: string): Promise<Decision | undefined> {
    if (this.#flags.has(flag)) {
      return this.#flags.get(flag);
    }
    // Whoever comes back here in a loop finds a flag that is not there.
    this.#flags.set(flag, undefined);
    const setting = this.#known.flags[flag];
    const decision = setting && (await this.#deeper(() => this.#first(flag, setting), undefined));
    this.#flags.set(flag, decision);
    return decision;
  }

  async #isIn(segment: string): Promise<boolean> {
    const found = this.#segments.get(segment);
    if (found !== undefined) {
      return found;
    }
    this.#segments.set(segment, false);
    const isIn = await this.#deeper(() => this.#belongs(segment), false);
    this.#segments.set(segment, isIn);
    return isIn;
  }

  async #deeper<T>(work: () => Promise<T>, otherwise: T): Promise<T> {
    if (this.#depth >= DEEPEST) {
      return otherwise;
    }
    this.#depth += 1;
    const done = await work();
    this.#depth -= 1;
    return done;
  }

  async #first(flag: string, setting: Setting): Promise<Decision> {
    const off = { variation: setting.off, place: null, isCompared: false };
    if (!setting.is_on) {
      return off;
    }
    for (const need of setting.needs) {
      const given = await this.decide(need.flag);
      const isOn = this.#known.flags[need.flag]?.is_on;
      if (isOn !== true || given?.variation !== need.variation) {
        return off;
      }
    }
    return this.#among(flag, setting);
  }

  async #among(flag: string, setting: Setting): Promise<Decision> {
    const chosen = setting.chosen.find(({ kind, key, until }) => {
      const isOver = typeof until === 'string' && timeOf(until) <= this.#known.now;
      return !isOver && keyOf(this.#who, kind) === key;
    });
    if (chosen !== undefined) {
      return { variation: chosen.variation, place: null, isCompared: false };
    }
    for (const { id, all, serve } of setting.rules) {
      if (await this.#allFit(all)) {
        return this.#at(flag, setting, id, serve);
      }
    }
    return this.#at(flag, setting, null, setting.otherwise);
  }

  async #at(flag: string, setting: Setting, rule: string | null, serve: Serve): Promise<Decision> {
    const [variation, isCompared] = await this.#served(serve, `${flag}:${setting.draw}`);
    return { variation, place: { rule }, isCompared };
  }

  async #served(serve: Serve, drawnFor: string): Promise<Served> {
    if (serve.type === 'one') {
      return [serve.variation, false];
    }
    const { by } = serve;
    const drawn = this.#drawnBy(by);
    const draw =
      drawn === undefined ? undefined : await this.#known.draw(`${drawnFor}:${by.kind}:${drawn}`);
    return serve.type === 'split'
      ? [split(serve.shares, draw), draw !== undefined]
      : changing(serve, draw, this.#known.now);
  }

  /** Only a text or a whole number stays the same however it is written. */
  #drawnBy({ kind, attribute }: By): string | undefined {
    const found = find(this.#who, kind, attribute ?? 'key');
    if (typeof found === 'number') {
      return digitsOf(found);
    }
    return typeof found === 'string' && found !== '' ? found : undefined;
  }

  async #allFit(clauses: Clauses): Promise<boolean> {
    for (const clause of clauses) {
      const isTrue =
        clause.is === 'in_segment'
          ? (await this.#isInOne(clause.values)) !== clause.not
          : fits(clause, this.#who);
      if (!isTrue) {
        return false;
      }
    }
    return true;
  }

  async #isInOne(segments: readonly unknown[]): Promise<boolean> {
    for (const segment of segments) {
      if (typeof segment === 'string' && (await this.#isIn(segment))) {
        return true;
      }
    }
    return false;
  }

  async #belongs(name: string): Promise<boolean> {
    for (const { all, share_bps, by } of this.#known.segments[name]?.rules ?? []) {
      if ((await this.#allFit(all)) && (await this.#isDrawn(name, share_bps, by))) {
        return true;
      }
    }
    return false;
  }

  async #isDrawn(name: string, share: number | null | undefined, by: By): Promise<boolean> {
    if (typeof share !== 'number') {
      return true;
    }
    const drawn = this.#drawnBy(by);
    return (
      drawn !== undefined && (await this.#known.draw(`segment ${name}:${by.kind}:${drawn}`)) < share
    );
  }
}

/** Draws as the instance does, with its key. */
export async function drawer(key: string): Promise<Known['draw']> {
  const plain = atob(key.replaceAll('-', '+').replaceAll('_', '/'));
  const bytes = Uint8Array.from(plain, (letter) => letter.charCodeAt(0));
  const how = { name: 'HMAC', hash: 'SHA-256' };
  const secret = await crypto.subtle.importKey('raw', bytes, how, false, ['sign']);
  return async (text) => {
    const mark = await crypto.subtle.sign('HMAC', secret, new TextEncoder().encode(text));
    return Number(new DataView(mark).getBigUint64(0) % 10_000n);
  };
}
