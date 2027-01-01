import type { Use } from './leads-somewhere.ts';
import type { KeyExchange } from './key-exchange.ts';
import type { Files } from './tar.ts';

/** What one call of Wrangler used, said and changed. */
export interface Ran {
  readonly code: number;
  readonly out: string;
  readonly err: string;
  /** The addresses Wrangler said it deployed to. */
  readonly deployed_to: readonly string[];
}

/** Options for one call of Wrangler. */
export interface WranglerMore {
  readonly stdin?: string;
  readonly account?: string;
  readonly is_talk?: boolean;
}

/** One request to an address of an instance. */
export interface AskRequest {
  readonly method: 'GET' | 'POST';
  readonly key?: string;
  /** JSON text for the request body. */
  readonly body?: string;
  /** How long the answer may take, when that is longer than usual. */
  readonly patience_ms?: number;
}

/** What an address answered, or null when there was no answer. */
export interface AskAnswer {
  readonly status: number;
  readonly body: string;
}

/**
 * Everything outside this tool, as one interface: the tests use a made-up Cloudflare behind it, and
 * the real one starts Wrangler and requests over the network.
 */
export interface World {
  wrangler(args: readonly string[], more?: WranglerMore): Promise<Ran>;
  ask(address: string, request: AskRequest): Promise<AskAnswer | null>;
  /** Whether a host name leads to some address already. */
  leads_somewhere(host: string): Promise<Use>;
  download(address: string): Promise<Uint8Array | null>;
  /** Whether connections from here can withstand a quantum computer. */
  knows_hybrid(): boolean;
  key_exchange(address: string): Promise<KeyExchange>;
  read(path: string): Uint8Array | null;
  write(path: string, bytes: Uint8Array): void;
  /** Reads every file of a folder, ignoring .git and node_modules. */
  read_folder(path: string): Files;
  /** Replaces the files of a folder, removing those that are gone and keeping .git and node_modules. */
  write_folder(path: string, files: Files): void;
  /** Writes files into a new private folder, runs work there, and always removes the folder. */
  unpacked<T>(files: Files, work: (folder: string) => Promise<T>): Promise<T>;
  random(bytes: number): Uint8Array;
  now(): number;
  wait(ms: number): Promise<void>;
  say(line: string): void;
  /** Asks the person at the terminal and answers what they typed. */
  read_line(): Promise<string>;
}
