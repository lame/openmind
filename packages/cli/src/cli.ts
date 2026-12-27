import { type Call, type Command, type Common, instanceOf, isForPerson, print } from './command.ts';
import { COMMANDS } from './commands/index.ts';
import { EXIT, type Exit, Failure, usage } from './failure.ts';
import { commandHelp, mainHelp, topicHelp } from './help.ts';
import type { Instance } from './instance.ts';
import { asJson, plain } from './output.ts';
import { notThere, runAction, showAction } from './run-action.ts';
import type { World } from './world.ts';

interface Typed {
  readonly common: Common;
  readonly isHelp: boolean;
  readonly isVersion: boolean;
  readonly words: readonly string[];
}

/** Takes out what counts for every command, wherever it stands. */
function read(typed: readonly string[]): Typed {
  const words: string[] = [];
  let profile: string | undefined;
  for (let at = 0; at < typed.length; at += 1) {
    const word = typed[at] ?? '';
    if (word === '--profile') {
      at += 1;
      profile = typed[at] ?? '';
    } else if (word.startsWith('--profile=')) {
      profile = word.slice('--profile='.length);
    } else {
      words.push(word);
    }
  }
  if (profile === '') {
    throw usage('--profile needs a name.', 'See: openmind auth list');
  }
  const rest = words.filter((word) => !['--json', '--help', '-h'].includes(word));
  const has = (...names: readonly string[]) => words.some((word) => names.includes(word));
  return {
    common: { profile, json: has('--json') },
    isHelp: has('--help', '-h'),
    // Many actions have a field of this name, so it counts only when it stands alone.
    isVersion: rest[0] === '--version',
    words: rest,
  };
}

function commandOf(words: readonly string[]): Command | undefined {
  return COMMANDS.find(({ name }) => name.split(' ').every((part, at) => words[at] === part));
}

/** A code may begin with `--`, so a command that takes one takes it as a word. */
function notOurs(command: Command, flag: string): null {
  if (command.takesAny === true) {
    return null;
  }
  const { name } = command;
  throw usage(`openmind ${name} has no --${flag}.`, `See: openmind ${name} --help`);
}

/** `--no-browser`, or with `=true` or `=false`. `null` if it is off. */
function switched(flag: string, said: string | undefined): string | null {
  if (said !== undefined && said !== 'true' && said !== 'false') {
    throw usage(`--${flag} is on or off, so it takes no value.`);
  }
  return said === 'false' ? null : '';
}

/** The value of a flag of ours, and how many words it took. */
function valueOf(command: Command, word: string, next: string | undefined) {
  const [flag = '', ...rest] = word.slice(2).split('=');
  const option = command.options?.find(({ name }) => name === flag);
  if (option === undefined) {
    return notOurs(command, flag);
  }
  const said = rest.length === 0 ? undefined : rest.join('=');
  if (option.value === undefined) {
    return { flag, value: switched(flag, said), took: 1 };
  }
  const value = said ?? next ?? '';
  if (value === '') {
    throw usage(`--${flag} needs a value: ${option.value}.`);
  }
  return { flag, value, took: said === undefined ? 2 : 1 };
}

/** The flags of one of our own commands. Those of an action come from its schema. */
function readOwn(command: Command, all: readonly string[]) {
  const words: string[] = [];
  const options = new Map<string, string>();
  const typed = all.slice(command.name.split(' ').length);
  let at = 0;
  while (at < typed.length) {
    const word = typed[at] ?? '';
    const flag = word.startsWith('--') ? valueOf(command, word, typed[at + 1]) : null;
    if (flag === null) {
      words.push(word);
    } else if (flag.value !== null) {
      options.set(flag.flag, flag.value);
    }
    at += flag?.took ?? 1;
  }
  return { words, options };
}

async function own(world: World, command: Command, typed: Typed): Promise<Exit> {
  if (typed.isHelp) {
    world.out(commandHelp(command));
    return EXIT.done;
  }
  return command.run({ world, common: typed.common, ...readOwn(command, typed.words) });
}

/** `tags`, or `tags list`, which other tools would call it. */
async function topic(
  { world, common }: Pick<Call, 'world' | 'common'>,
  instance: Instance,
  words: readonly string[],
): Promise<Exit> {
  const [name = ''] = words;
  const about = (await instance.actions()).filter((action) => action.topic === name);
  if (about.length === 0 || !(words[1] ?? '--').startsWith('--')) {
    throw await notThere(instance, words.filter((word) => !word.startsWith('--')).join(' '));
  }
  if (isForPerson({ world, common })) {
    world.out(topicHelp(name, about));
  } else {
    print({ world, common }, { items: about.map((one) => ({ ...one })) });
  }
  return EXIT.done;
}

async function action(world: World, typed: Typed): Promise<Exit> {
  const [name = '', ...rest] = typed.words;
  const instance = instanceOf({ world, common: typed.common });
  const known = name.replaceAll('-', '_');
  const found = /^[a-z0-9_]+$/.test(known) ? await instance.describe(known) : null;
  if (found === null) {
    return topic({ world, common: typed.common }, instance, typed.words);
  }
  const use = { world, common: typed.common, instance };
  return typed.isHelp ? showAction(use, found) : runAction(use, found, rest);
}

async function dispatch(world: World, version: string, given: readonly string[]): Promise<Exit> {
  const typed = read(given);
  if (typed.isVersion) {
    world.out(version);
    return EXIT.done;
  }
  const [first] = typed.words;
  if (first === 'help' && typed.words.length > 1) {
    return dispatch(world, version, [...given.filter((word) => word !== 'help'), '--help']);
  }
  if (first === undefined || first === 'help') {
    world.out(mainHelp(COMMANDS));
    return EXIT.done;
  }
  const command = commandOf(typed.words);
  if (command !== undefined) {
    return own(world, command, typed);
  }
  const inGroup = COMMANDS.filter(({ name }) => name.startsWith(`${first} `));
  if (inGroup.length > 0) {
    world.out(mainHelp(inGroup));
    return typed.words.length === 1 || typed.isHelp ? EXIT.done : EXIT.usage;
  }
  return action(world, typed);
}

function tell(world: World, failure: Failure, isJson: boolean): void {
  const { code, message, next, more } = failure;
  if (isJson || !world.isWatched) {
    world.err(asJson({ error: { ...more, code, message, next } }));
    return;
  }
  world.err([plain(message), ...next.map((one) => `  ${plain(one)}`)].join('\n'));
}

/** Such as a folder that can't be written. */
const unexpected = (failure: unknown) =>
  new Failure(
    EXIT.refused,
    'unexpected',
    failure instanceof Error ? failure.message : String(failure),
  );

/** Runs what was typed, and says how it ended. */
export async function cli(world: World, version: string, typed: readonly string[]): Promise<Exit> {
  try {
    return await dispatch(world, version, typed);
  } catch (failure) {
    const told = failure instanceof Failure ? failure : unexpected(failure);
    tell(world, told, typed.includes('--json'));
    return told.exit;
  }
}
