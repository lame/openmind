import { pathToFileURL } from 'node:url';
import { BrokenRelease } from './broken.ts';
import { backup, type BackupOptions } from './commands/backup.ts';
import { create, type CreateOptions } from './commands/create.ts';
import { doctor, type DoctorOptions } from './commands/doctor.ts';
import { goBack, type GoBackOptions } from './commands/go-back.ts';
import { upgrade, type UpgradeOptions } from './commands/upgrade.ts';
import { realWorld } from './real.ts';
import { Stopped } from './stopped.ts';
import type { World } from './world.ts';

type CommandName = 'create' | 'doctor' | 'upgrade' | 'go-back' | 'backup';

const VALUE_FLAGS: readonly string[] = ['--name', '--account', '--domain', '--release', '--trust'];
const DEFAULT_NAME = 'openmind';
const LONGEST_NAME = 40;
const NAME = /^[a-z0-9-]+$/u;
const DOMAIN = /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+$/iu;

interface Raw {
  name: string | undefined;
  account: string | undefined;
  domain: string | undefined;
  release: string | undefined;
  trust: string[];
  without_backup: boolean;
  help: boolean;
  positionals: string[];
  error: string | null;
}

interface AllowedFlags {
  readonly domain: boolean;
  readonly release: boolean;
  readonly trust: boolean;
  readonly without_backup: boolean;
}

const ALLOWED: Readonly<Record<CommandName, AllowedFlags>> = {
  create: { domain: true, release: true, trust: true, without_backup: false },
  doctor: { domain: false, release: false, trust: true, without_backup: false },
  upgrade: { domain: false, release: true, trust: true, without_backup: true },
  'go-back': { domain: false, release: false, trust: false, without_backup: true },
  backup: { domain: false, release: false, trust: false, without_backup: false },
};

type CommandParsed =
  | { readonly kind: 'create'; readonly options: CreateOptions }
  | { readonly kind: 'doctor'; readonly options: DoctorOptions }
  | { readonly kind: 'upgrade'; readonly options: UpgradeOptions }
  | { readonly kind: 'go-back'; readonly options: GoBackOptions }
  | { readonly kind: 'backup'; readonly options: BackupOptions };

type Parsed =
  { readonly kind: 'help' } | { readonly kind: 'error'; readonly message: string } | CommandParsed;

function emptyRaw(): Raw {
  return {
    name: undefined,
    account: undefined,
    domain: undefined,
    release: undefined,
    trust: [],
    without_backup: false,
    help: false,
    positionals: [],
    error: null,
  };
}

function setValue(raw: Raw, flag: string, value: string): void {
  if (flag === '--name') {
    raw.name = value;
  } else if (flag === '--account') {
    raw.account = value;
  } else if (flag === '--domain') {
    raw.domain = value;
  } else if (flag === '--release') {
    raw.release = value;
  } else {
    raw.trust.push(value);
  }
}

function isHelp(arg: string): boolean {
  return arg === '--help' || arg === '-h';
}

function takeFlag(raw: Raw, args: readonly string[], at: number): number | null {
  const arg = args[at] ?? '';
  if (!arg.startsWith('--')) {
    return null;
  }
  if (arg === '--without-backup') {
    raw.without_backup = true;
    return at;
  }
  if (!VALUE_FLAGS.includes(arg)) {
    raw.error = `Unknown option: ${arg}. Run with --help to see the options.`;
    return args.length;
  }
  const value = args[at + 1];
  if (value === undefined || value === '' || value.startsWith('--')) {
    raw.error = `${arg} needs a value after it. Run with --help to see the options.`;
    return args.length;
  }
  setValue(raw, arg, value);
  return at + 1;
}

function parseRaw(args: readonly string[]): Raw {
  const raw = emptyRaw();
  for (let at = 0; at < args.length; at += 1) {
    const arg = args[at] ?? '';
    if (isHelp(arg)) {
      raw.help = true;
      continue;
    }
    if (arg.startsWith('-')) {
      const next = takeFlag(raw, args, at);
      if (next === null) {
        raw.error = `Unknown option: ${arg}. Run with --help to see the options.`;
        return raw;
      }
      at = next;
      if (raw.error !== null) {
        return raw;
      }
      continue;
    }
    raw.positionals.push(arg);
  }
  return raw;
}

function isCommand(value: string): value is CommandName {
  return (
    value === 'create' ||
    value === 'doctor' ||
    value === 'upgrade' ||
    value === 'go-back' ||
    value === 'backup'
  );
}

function flagProblem(raw: Raw, command: CommandName): string | null {
  const allowed = ALLOWED[command];
  if (raw.domain !== undefined && !allowed.domain) {
    return `${command} does not take --domain. Run with --help to see its options.`;
  }
  if (raw.release !== undefined && !allowed.release) {
    return `${command} does not take --release. Run with --help to see its options.`;
  }
  if (raw.trust.length > 0 && !allowed.trust) {
    return `${command} does not take --trust. Run with --help to see its options.`;
  }
  if (raw.without_backup && !allowed.without_backup) {
    return `${command} does not take --without-backup. Run with --help to see its options.`;
  }
  return null;
}

function valueProblem(raw: Raw, command: CommandName): string | null {
  const name = raw.name ?? DEFAULT_NAME;
  if (name.length > LONGEST_NAME || !NAME.test(name)) {
    return 'The Worker name must use lower-case letters, digits and dashes, and be at most 40 characters long. Choose a name such as openmind, then try again.';
  }
  if (raw.domain !== undefined && !DOMAIN.test(raw.domain)) {
    return `The domain ${raw.domain} is not a host name. Give a host name such as book.example.com after --domain.`;
  }
  return flagProblem(raw, command);
}

function commandParsed(raw: Raw, command: CommandName, name: string): CommandParsed {
  if (command === 'create') {
    return {
      kind: 'create',
      options: {
        name,
        account: raw.account,
        domain: raw.domain,
        release: raw.release,
        trust: raw.trust,
      },
    };
  }
  if (command === 'doctor') {
    return {
      kind: 'doctor',
      options: { name, account: raw.account, trust: raw.trust },
    };
  }
  if (command === 'upgrade') {
    return {
      kind: 'upgrade',
      options: {
        name,
        account: raw.account,
        release: raw.release,
        trust: raw.trust,
        without_backup: raw.without_backup,
      },
    };
  }
  if (command === 'go-back') {
    return {
      kind: 'go-back',
      options: { name, account: raw.account, without_backup: raw.without_backup },
    };
  }
  return { kind: 'backup', options: { name, account: raw.account } };
}

function parse(args: readonly string[]): Parsed {
  const raw = parseRaw(args);
  if (raw.help) {
    return { kind: 'help' };
  }
  if (raw.error !== null) {
    return { kind: 'error', message: raw.error };
  }
  const word = raw.positionals[0];
  if (word === undefined) {
    return { kind: 'help' };
  }
  if (!isCommand(word)) {
    return {
      kind: 'error',
      message: `Unknown command: ${word}. Run with --help to see the commands.`,
    };
  }
  const extra = raw.positionals[1];
  if (extra !== undefined) {
    return {
      kind: 'error',
      message: `Unknown word: ${extra}. Run with --help to see the commands.`,
    };
  }
  const problem = valueProblem(raw, word);
  if (problem !== null) {
    return { kind: 'error', message: problem };
  }
  return commandParsed(raw, word, raw.name ?? DEFAULT_NAME);
}

function sayHelp(world: World): void {
  world.say('openmind-host installs and looks after an Openmind in your own Cloudflare account.');
  world.say('Usage:');
  world.say('  openmind-host create [--domain <host>] [--release <file>] [--trust <file>]');
  world.say('  openmind-host doctor [--trust <file>]');
  world.say('  openmind-host upgrade [--release <file>] [--trust <file>] [--without-backup]');
  world.say('  openmind-host go-back [--without-backup]');
  world.say('  openmind-host backup');
  world.say('Options:');
  world.say('  --name <worker>   the Worker name (default: openmind)');
  world.say('  --account <id>    the Cloudflare account, when you have more than one');
  world.say('  --help            show this help');
}

function reportFailure(world: World, error: unknown): number {
  if (error instanceof BrokenRelease || error instanceof Stopped) {
    world.say(error.message);
    return 1;
  }
  if (error instanceof Error) {
    world.say(error.message);
    return 1;
  }
  world.say('Something went wrong. Run the command again, and ask for help if it keeps failing.');
  return 1;
}

async function dispatch(world: World, parsed: CommandParsed): Promise<number> {
  if (parsed.kind === 'create') {
    return await create(world, parsed.options);
  }
  if (parsed.kind === 'doctor') {
    return await doctor(world, parsed.options);
  }
  if (parsed.kind === 'upgrade') {
    return await upgrade(world, parsed.options);
  }
  if (parsed.kind === 'go-back') {
    return await goBack(world, parsed.options);
  }
  return await backup(world, parsed.options);
}

/** Runs the command line with a World, and answers the exit code. */
export async function run(args: readonly string[], world: World): Promise<number> {
  const parsed = parse(args);
  if (parsed.kind === 'help') {
    sayHelp(world);
    return 0;
  }
  if (parsed.kind === 'error') {
    world.say(parsed.message);
    return 2;
  }
  try {
    return await dispatch(world, parsed);
  } catch (error) {
    return reportFailure(world, error);
  }
}

function invokedDirectly(): boolean {
  const entry = process.argv[1];
  if (entry === undefined) {
    return false;
  }
  try {
    return pathToFileURL(entry).href === import.meta.url;
  } catch {
    return false;
  }
}

/** Runs the command line with a World, and answers the exit code. */
export async function main(
  args: readonly string[] = process.argv.slice(2),
  world: World = realWorld,
): Promise<number> {
  return await run(args, world);
}

async function entry(): Promise<void> {
  process.exitCode = await main();
}

if (invokedDirectly()) {
  void entry();
}
