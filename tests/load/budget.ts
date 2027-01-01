/** The most that a load test may ask of an instance that somebody pays for. */
export interface Most {
  readonly requests: number;
  readonly minutes: number;
}

/**
 * Counts what is asked elsewhere. `over` is called instead of the request that would be one too many, and
 * it has to end the run: whoever catches a fault and goes on would otherwise only ask again.
 */
export class Budget {
  readonly #most: Most;
  readonly #now: () => number;
  readonly #over: (why: string) => never;
  readonly #began: number;
  #asked = 0;

  constructor(most: Most, now: () => number, over: (why: string) => never) {
    for (const [name, value] of Object.entries(most)) {
      if (!(Number.isFinite(value) && value > 0)) {
        throw new Error(`the most ${name} must be a number above 0`);
      }
    }
    this.#most = most;
    this.#now = now;
    this.#over = over;
    this.#began = now();
  }

  /** Ends the run when the time is over, also while nothing more is asked because an answer never comes. */
  watch(): void {
    setTimeout(() => {
      this.#tooLong();
    }, this.#most.minutes * 60_000).unref();
  }

  get asked(): number {
    return this.#asked;
  }

  /** Before each request. */
  spend(): void {
    if (this.#asked >= this.#most.requests) {
      this.#over(`it has asked ${String(this.#asked)} times, the most that was allowed`);
    }
    if (this.#now() - this.#began >= this.#most.minutes * 60_000) {
      this.#tooLong();
    }
    this.#asked += 1;
  }

  #tooLong(): never {
    return this.#over(
      `it ran for ${String(this.#most.minutes)} minutes, the longest that was allowed`,
    );
  }
}
