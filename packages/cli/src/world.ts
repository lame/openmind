import type { Browser } from './check/browser.ts';
import type { Instant } from './time.ts';

export interface Answer {
  readonly status: number;
  readonly retryAfter: number | null;
  readonly body: string;
}

export interface Asked {
  readonly method: 'GET' | 'POST';
  readonly headers?: Readonly<Record<string, string>>;
  readonly body?: string;
}

/** Waits for the browser to come back from the sign-in. */
export interface Listening {
  readonly address: string;
  /** What stood in the address that it came back to. `null` if nobody came in time. */
  readonly answer: Promise<URLSearchParams | null>;
  readonly close: () => void;
}

/** Everything outside this program. The tests give it one that is made up. */
export interface World {
  readonly env: Readonly<Record<string, string | undefined>>;
  /** Whether a person sees what is printed. Otherwise it is a program, which gets JSON. */
  readonly isWatched: boolean;
  /** Whether someone can answer a question. */
  readonly canAnswer: boolean;
  readonly out: (text: string) => void;
  readonly err: (text: string) => void;
  /** All that is piped in. */
  readonly input: () => Promise<string>;
  readonly question: (text: string) => Promise<string>;
  readonly read: (path: string) => string | null;
  /** In a folder and a file that only this person can read. `null` removes it. */
  readonly keep: (path: string, text: string | null) => void;
  /** The names of the files in a folder. None if it is not there. */
  readonly list: (folder: string) => readonly string[];
  readonly folders: { readonly settings: string; readonly cache: string };
  readonly join: (...parts: readonly string[]) => string;
  /** Whether connections from here can withstand a quantum computer. */
  readonly knowsHybrid: () => boolean;
  /** Throws if there is no answer, with the reason in words. */
  readonly ask: (address: string, asked: Asked) => Promise<Answer>;
  readonly now: () => Instant;
  readonly wait: (milliseconds: number) => Promise<void>;
  /** Text that nobody can guess. */
  readonly random: () => string;
  /** A SHA-256 in base64url. */
  readonly hash: (text: string) => string;
  readonly browse: (address: string) => void;
  /** One without a window, which shows us what it sees. Throws a `Failure` if there is none. */
  readonly openBrowser: (path: string | undefined) => Promise<Browser>;
  /** Whatever comes without this `state` is not our browser, and is passed over. */
  readonly listen: (state: string, milliseconds: number) => Promise<Listening>;
}
