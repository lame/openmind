import { sendTo } from '../instance.ts';

/** One answer of the instance, and how long someone waited for it. */
export interface Waited {
  readonly kind: string;
  /** When it was asked, in milliseconds from the start of the rush. */
  readonly at: number;
  readonly ms: number;
  readonly status: number;
  /** Why it was refused. */
  readonly code: string | null;
}

/** Someone with a browser, and with a network of their own. */
export interface Someone {
  readonly cookie: string;
  /** Left out elsewhere: only Cloudflare itself may say where someone comes from. */
  readonly ip: string | null;
}

export interface Answered {
  readonly status: number;
  readonly answer: unknown;
}

export interface Wanted {
  readonly kind: string;
  readonly who: Someone | null;
  readonly path: string;
  readonly input?: object;
  /** Of this press. The same one twice is one press that was sent twice. */
  readonly key?: string;
}

const codeOf = (answer: unknown): string | null => {
  const code: unknown = answer instanceof Object ? Reflect.get(answer, 'code') : null;
  return typeof code === 'string' ? code : null;
};

/** Asks one instance, and writes down how long each answer took. */
export class Asking {
  readonly origin: string;
  readonly waited: Waited[] = [];
  readonly #start = performance.now();
  readonly #rush: string;
  #presses = 0;

  constructor(origin: string, rush: string) {
    this.origin = origin;
    this.#rush = rush;
  }

  now(): number {
    return performance.now() - this.#start;
  }

  newKey(): string {
    this.#presses += 1;
    return `${this.#rush}-press-${String(this.#presses).padStart(7, '0')}`;
  }

  async ask({ kind, who, path, input, key }: Wanted): Promise<Answered> {
    const headers: Record<string, string> = { Origin: this.origin };
    if (who !== null) {
      headers['Cookie'] = who.cookie;
    }
    if (who?.ip) {
      headers['CF-Connecting-IP'] = who.ip;
    }
    const at = this.now();
    const done = (status: number, answer: unknown): Answered => {
      this.waited.push({ kind, at, ms: this.now() - at, status, code: codeOf(answer) });
      return { status, answer };
    };
    try {
      if (input === undefined) {
        const got = await sendTo(this.origin, path, { headers });
        return done(got.status, await got.json());
      }
      headers['Idempotency-Key'] = key ?? this.newKey();
      const body = JSON.stringify(input);
      const got = await sendTo(this.origin, path, { method: 'POST', headers, body });
      return done(got.status, await got.json());
    } catch (fault) {
      // A lost connection, or an answer that is none. Both count as broken.
      return done(599, { code: String(fault) });
    }
  }
}
