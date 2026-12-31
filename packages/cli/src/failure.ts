import type { Fields } from './json.ts';

/** How the program ends. They never change, because scripts count on them. */
export const EXIT = {
  done: 0,
  /** Openmind refused it, or a check found something. */
  refused: 1,
  /** The command was written in a wrong way. */
  usage: 2,
  /** Nobody is signed in, or not any more. */
  signIn: 3,
  /** Nothing is done yet: a person has to agree first. */
  waits: 4,
  /** No answer. It can be tried again. */
  unreachable: 5,
} as const;
export type Exit = (typeof EXIT)[keyof typeof EXIT];

/** Ends the command. The message is for a person or an assistant, and `next` says what helps. */
export class Failure extends Error {
  readonly exit: Exit;
  readonly code: string;
  readonly next: readonly string[];
  /** What else a program may want to know. */
  readonly more: Fields;

  constructor(
    exit: Exit,
    code: string,
    message: string,
    { next = [], more = {} }: { next?: readonly string[]; more?: Fields } = {},
  ) {
    super(message);
    this.exit = exit;
    this.code = code;
    this.next = next;
    this.more = more;
  }
}

export const usage = (message: string, ...next: readonly string[]) =>
  new Failure(EXIT.usage, 'wrong_usage', message, { next });
