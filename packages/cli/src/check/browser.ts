import type { Fields, Json } from '../json.ts';

/** Something a name stood on, and what is around it, from near to far. */
export interface Spot {
  readonly name: string;
  readonly where: string;
  readonly around: readonly Around[];
}
export interface Around {
  /** Without what is crossed out. */
  readonly text: string;
  /** The `datetime` of each `<time>` in it. */
  readonly times: readonly string[];
}

/** What the page itself shows. */
export interface Shown {
  readonly spots: readonly Spot[];
  /** What it tells search engines. */
  readonly told: readonly string[];
  readonly fields: readonly { readonly where: string; readonly about: string }[];
  readonly frames: readonly string[];
  readonly policies: readonly string[];
}

/** Something a page asked for. The kind is `Script`, `Fetch`, `Document` and so on. */
export interface Tried {
  readonly kind: string;
  readonly address: string;
}

/** One page, as a visitor's browser had it. */
export interface Visit {
  /** Where it ended up, or where it should be. */
  readonly address: string;
  /** Why it is not there, if it is not. */
  readonly failed: string | null;
  /** The page and its scripts, but nothing of another address than those. */
  readonly sources: readonly { readonly address: string; readonly text: string }[];
  /** Every address it asked, also in vain. */
  readonly asked: readonly string[];
  /** What was refused, with the answer. */
  readonly refused: readonly {
    readonly address: string;
    readonly status: number;
    readonly body: string;
  }[];
  /** What came, and what the page's own policy kept from coming. */
  readonly came: readonly Tried[];
  readonly blocked: readonly Tried[];
  readonly errors: readonly string[];
  /** From the answer that brought the page. */
  readonly policies: readonly string[];
  /** What a mouse can press and a keyboard can't. */
  readonly unreachable: readonly string[];
  /** Looks for these names in it. */
  readonly look: (names: readonly string[]) => Promise<Shown>;
}

/** A real one, on this computer. */
export interface Browser {
  readonly visit: (address: string) => Promise<Visit>;
  readonly close: () => Promise<void>;
}

/** Sends one order to the browser. */
export type Send = (method: string, params?: Fields) => Promise<Json>;
