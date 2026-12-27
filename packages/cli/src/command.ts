import { usage } from './failure.ts';
import type { Exit } from './failure.ts';
import { Instance } from './instance.ts';
import type { Json } from './json.ts';
import { asJson, plain, readable } from './output.ts';
import { chosen } from './profiles.ts';
import type { World } from './world.ts';

export interface Option {
  readonly name: string;
  /** What to write after it. A switch has none. */
  readonly value?: string;
  readonly about: string;
}

/** What counts for every command. */
export interface Common {
  readonly profile: string | undefined;
  readonly json: boolean;
}

/** One use of a command. */
export interface Call {
  readonly world: World;
  readonly common: Common;
  /** What stood there without a flag. */
  readonly words: readonly string[];
  readonly options: ReadonlyMap<string, string>;
}

/**
 * A command of this tool itself. What Openmind can do comes from the instance, and is not one of
 * these. A command that needs something large loads it in `run`, so that the others stay quick.
 */
export interface Command {
  /** One or two words, such as `auth login`. */
  readonly name: string;
  /** What it takes without a flag, such as `<address>`. */
  readonly takes?: string;
  readonly about: string;
  readonly options?: readonly Option[];
  /** What it takes may begin with two dashes, as one code in some thousands does. */
  readonly takesAny?: boolean;
  readonly run: (call: Call) => Promise<Exit>;
}

export const instanceOf = ({ world, common }: Pick<Call, 'world' | 'common'>) =>
  new Instance(world, chosen(world, common.profile));

type Teller = Pick<Call, 'world' | 'common'>;

export const isForPerson = ({ world, common }: Teller) => world.isWatched && !common.json;

/** The answer goes to where another program reads it. Everything else goes to the errors. */
export function print(call: Teller, value: Json): void {
  call.world.out(isForPerson(call) ? readable(value) : asJson(value));
}

/** Something to know beside the answer. For a program each one is a line of JSON. */
export function note(call: Teller, text: string): void {
  call.world.err(
    isForPerson(call) ? text.split('\n').map(plain).join('\n') : asJson({ note: text }),
  );
}

/** Names the profile in a command to run next, if it was named in this one. */
export const same = ({ common }: Pick<Call, 'common'>) =>
  common.profile === undefined ? '' : ` --profile ${common.profile}`;

export function only(call: Call, what: string): string {
  const [word, ...more] = call.words;
  if (word === undefined || more.length > 0) {
    throw usage(`This takes one ${what}.`);
  }
  return word;
}

export const line = ({ name, takes, options = [] }: Command) =>
  [
    `openmind ${name}`,
    takes,
    ...options.map(({ name: one, value }) =>
      value === undefined ? `[--${one}]` : `[--${one} ${value}]`,
    ),
  ]
    .filter((part) => part !== undefined)
    .join(' ');
