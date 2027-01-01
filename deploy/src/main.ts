import { realpathSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { BrokenRelease } from './broken.ts';
import { backup, type BackupOptions } from './commands/backup.ts';
import { create, type CreateOptions } from './commands/create.ts';
import { doctor, type DoctorOptions } from './commands/doctor.ts';
import { goBack, type GoBackOptions } from './commands/go-back.ts';
import { moveIn, type MoveInOptions } from './commands/move-in.ts';
import { propose, type ProposeOptions } from './commands/propose.ts';
import { held, restore, type HeldOptions, type RestoreOptions } from './commands/restore.ts';
import { upgrade, type UpgradeOptions } from './commands/upgrade.ts';
import { realWorld } from './real.ts';
import { isRegion, regionList } from './near.ts';
import { Stopped } from './stopped.ts';
import type { World } from './world.ts';

const COMMANDS = [
  'create',
  'doctor',
  'upgrade',
  'propose',
  'go-back',
  'backup',
  'restore',
  'held',
  'move-in',
] as const;
type CommandName = (typeof COMMANDS)[number];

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
  root_secret: string | undefined;
  backup: string | undefined;
  then: string | undefined;
  folder: string | undefined;
  report: string | undefined;
  without_backup: boolean;
  take_address: boolean;
  near: string | undefined;
  other_side_is_gone: boolean;
  call_off: boolean;
  forget: boolean;
  yes: boolean;
  help: boolean;
  positionals: string[];
  error: string | null;
}

/** What each command takes beside --name and --account. */
const ALLOWED: Readonly<Record<CommandName, readonly string[]>> = {
  create: ['--domain', '--take-address', '--near', '--release', '--trust', '--root-secret'],
  doctor: ['--trust'],
  upgrade: ['--release', '--trust', '--without-backup'],
  propose: ['--folder', '--report', '--release', '--trust'],
  'go-back': ['--without-backup'],
  backup: [],
  restore: ['--backup', '--yes', '--without-backup', '--other-side-is-gone'],
  held: ['--then'],
  'move-in': [
    '--domain',
    '--take-address',
    '--near',
    '--release',
    '--trust',
    '--call-off',
    '--forget',
  ],
};

type CommandParsed =
  | { readonly kind: 'create'; readonly options: CreateOptions }
  | { readonly kind: 'doctor'; readonly options: DoctorOptions }
  | { readonly kind: 'upgrade'; readonly options: UpgradeOptions }
  | { readonly kind: 'propose'; readonly options: ProposeOptions }
  | { readonly kind: 'go-back'; readonly options: GoBackOptions }
  | { readonly kind: 'backup'; readonly options: BackupOptions }
  | { readonly kind: 'restore'; readonly options: RestoreOptions }
  | { readonly kind: 'held'; readonly options: HeldOptions }
  | { readonly kind: 'move-in'; readonly options: MoveInOptions };

type Parsed =
  { readonly kind: 'help' } | { readonly kind: 'error'; readonly message: string } | CommandParsed;

function emptyRaw(): Raw {
  return {
    name: undefined,
    account: undefined,
    domain: undefined,
    release: undefined,
    trust: [],
    root_secret: undefined,
    backup: undefined,
    then: undefined,
    folder: undefined,
    report: undefined,
    without_backup: false,
    take_address: false,
    near: undefined,
    other_side_is_gone: false,
    call_off: false,
    forget: false,
    yes: false,
    help: false,
    positionals: [],
    error: null,
  };
}

const FLAGS: Readonly<
  Record<
    string,
    'yes' | 'without_backup' | 'take_address' | 'other_side_is_gone' | 'call_off' | 'forget'
  >
> = {
  '--yes': 'yes',
  '--without-backup': 'without_backup',
  '--take-address': 'take_address',
  '--other-side-is-gone': 'other_side_is_gone',
  '--call-off': 'call_off',
  '--forget': 'forget',
};

const SETTERS: Readonly<Record<string, (raw: Raw, value: string) => void>> = {
  '--name': (raw, value) => {
    raw.name = value;
  },
  '--account': (raw, value) => {
    raw.account = value;
  },
  '--domain': (raw, value) => {
    // Cloudflare keeps it so, and it is compared with what is kept.
    raw.domain = value.toLowerCase();
  },
  '--near': (raw, value) => {
    raw.near = value.toLowerCase();
  },
  '--release': (raw, value) => {
    raw.release = value;
  },
  '--trust': (raw, value) => {
    raw.trust.push(value);
  },
  '--root-secret': (raw, value) => {
    raw.root_secret = value;
  },
  '--backup': (raw, value) => {
    raw.backup = value;
  },
  '--then': (raw, value) => {
    raw.then = value;
  },
  '--folder': (raw, value) => {
    raw.folder = value;
  },
  '--report': (raw, value) => {
    raw.report = value;
  },
};

function isHelp(arg: string): boolean {
  return arg === '--help' || arg === '-h';
}

function takeFlag(raw: Raw, args: readonly string[], at: number): number | null {
  const arg = args[at] ?? '';
  if (!arg.startsWith('--')) {
    return null;
  }
  const flag = FLAGS[arg];
  if (flag !== undefined) {
    raw[flag] = true;
    return at;
  }
  const set = SETTERS[arg];
  if (set === undefined) {
    raw.error = `Unknown option: ${arg}. Run with --help to see the options.`;
    return args.length;
  }
  const value = args[at + 1] ?? '';
  if (value === '' || value.startsWith('--')) {
    raw.error = `${arg} needs a value after it. Run with --help to see the options.`;
    return args.length;
  }
  set(raw, value);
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
  return COMMANDS.some((command) => command === value);
}

function given(raw: Raw): readonly string[] {
  const flags: readonly (readonly [string, boolean])[] = [
    ['--domain', raw.domain !== undefined],
    ['--release', raw.release !== undefined],
    ['--trust', raw.trust.length > 0],
    ['--root-secret', raw.root_secret !== undefined],
    ['--backup', raw.backup !== undefined],
    ['--then', raw.then !== undefined],
    ['--folder', raw.folder !== undefined],
    ['--report', raw.report !== undefined],
    ['--yes', raw.yes],
    ['--without-backup', raw.without_backup],
    ['--take-address', raw.take_address],
    ['--near', raw.near !== undefined],
    ['--other-side-is-gone', raw.other_side_is_gone],
    ['--call-off', raw.call_off],
    ['--forget', raw.forget],
  ];
  return flags.filter(([, isThere]) => isThere).map(([flag]) => flag);
}

function flagProblem(raw: Raw, command: CommandName): string | null {
  const wrong = given(raw).find((flag) => !ALLOWED[command].includes(flag));
  if (wrong !== undefined) {
    return `${command} does not take ${wrong}. Run with --help to see its options.`;
  }
  if (raw.then !== undefined && raw.then !== 'send' && raw.then !== 'drop') {
    return 'After --then comes send or drop. Run with --help to see its options.';
  }
  if (raw.yes && raw.backup === undefined) {
    return 'Say which backup to restore with --backup <id>. Run npx openmind-host restore to see them.';
  }
  if (command === 'propose' && raw.folder === undefined) {
    return 'propose needs the folder of the copied repository after --folder. Run with --help to see the options.';
  }
  if (command === 'move-in') {
    return moveInProblem(raw);
  }
  return null;
}

function moveInProblem(raw: Raw): string | null {
  if (raw.call_off && raw.forget) {
    return 'Use --call-off or --forget, not both. Run with --help to see its options.';
  }
  if (!raw.call_off && !raw.forget) {
    return null;
  }
  const option = raw.call_off ? '--call-off' : '--forget';
  const also = ['--domain', '--take-address', '--near', '--release', '--trust'].find((flag) =>
    given(raw).includes(flag),
  );
  if (also !== undefined) {
    return `${option} cannot be used with ${also}. Run with --help to see its options.`;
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
  if (raw.take_address && raw.domain === undefined) {
    return '--take-address needs the address after --domain. Run with --help to see the options.';
  }
  if (raw.near !== undefined && !isRegion(raw.near)) {
    return `After --near comes one of these:\n${regionList()}`;
  }
  return flagProblem(raw, command);
}

function proposeOptions(raw: Raw): ProposeOptions {
  return {
    folder: raw.folder ?? '.',
    release: raw.release,
    trust: raw.trust,
    report: raw.report,
  };
}

function heldOptions(
  raw: Raw,
  whose: { readonly name: string; readonly account: string | undefined },
): HeldOptions {
  const then = raw.then === 'send' || raw.then === 'drop' ? raw.then : undefined;
  return { ...whose, then };
}

function commandParsed(raw: Raw, command: CommandName, name: string): CommandParsed {
  const { account, release, trust, backup: id, yes, without_backup } = raw;
  const whose = { name, account };
  const { domain, take_address, near } = raw;
  const fresh = { ...whose, domain, take_address, near, release, trust };
  switch (command) {
    case 'create':
      return { kind: 'create', options: { ...fresh, root_secret: raw.root_secret } };
    case 'doctor':
      return { kind: 'doctor', options: { ...whose, trust } };
    case 'upgrade':
      return { kind: 'upgrade', options: { ...whose, release, trust, without_backup } };
    case 'propose':
      return { kind: 'propose', options: proposeOptions(raw) };
    case 'go-back':
      return { kind: 'go-back', options: { ...whose, without_backup } };
    case 'backup':
      return { kind: 'backup', options: whose };
    case 'restore':
      return {
        kind: 'restore',
        options: {
          ...whose,
          backup: id,
          yes,
          without_backup,
          other_side_is_gone: raw.other_side_is_gone,
        },
      };
    case 'held':
      return { kind: 'held', options: heldOptions(raw, whose) };
    case 'move-in':
      return {
        kind: 'move-in',
        options: { ...fresh, call_off: raw.call_off, forget: raw.forget },
      };
  }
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
  world.say(
    '  openmind-host create [--near <region>] [--domain <host> [--take-address]] [--release <file>] [--trust <file>] [--root-secret <file>]',
  );
  world.say(
    '    Installs it, or finishes and repairs what is there. With --take-address also at an address that leads elsewhere now.',
  );
  world.say('    A new one needs --near: the region in which its database is made for good.');
  world.say('  openmind-host doctor [--trust <file>]');
  world.say('  openmind-host upgrade [--release <file>] [--trust <file>] [--without-backup]');
  world.say(
    '  openmind-host propose --folder <path> [--release <file>] [--trust <file>] [--report <file>]',
  );
  world.say(
    '    Writes a newer release into a copied repository, and with --report its proposal text.',
  );
  world.say('  openmind-host go-back [--without-backup]');
  world.say('  openmind-host backup');
  world.say(
    '  openmind-host restore [--backup <id>] [--yes] [--without-backup] [--other-side-is-gone]',
  );
  world.say(
    '    Lists the backups, shows what one would bring back, or with --yes restores it. With --other-side-is-gone it restores the side that is left of a move, after you type the words.',
  );
  world.say('  openmind-host held [--then send|drop]');
  world.say('    Shows what a restore holds back, or lets it go.');
  world.say(
    '  openmind-host move-in [--near <region>] [--domain <host> [--take-address]] [--release <file>] [--trust <file>] [--call-off | --forget]',
  );
  world.say(
    '    Moves a studio here with the owner’s ticket, or calls the move off or forgets it.',
  );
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
  switch (parsed.kind) {
    case 'create':
      return await create(world, parsed.options);
    case 'doctor':
      return await doctor(world, parsed.options);
    case 'upgrade':
      return await upgrade(world, parsed.options);
    case 'propose':
      return await propose(world, parsed.options);
    case 'go-back':
      return await goBack(world, parsed.options);
    case 'backup':
      return await backup(world, parsed.options);
    case 'restore':
      return await restore(world, parsed.options);
    case 'held':
      return await held(world, parsed.options);
    case 'move-in':
      return await moveIn(world, parsed.options);
  }
}

/** The root key goes to Cloudflare from here. What is recorded of that should never open. */
const OLD_NODE =
  'This Node.js cannot make connections that withstand quantum computers. Install the newest Node.js 22 or 24 from https://nodejs.org, then try again. If you have that, look whether NODE_OPTIONS limits TLS.';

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
  if (!world.knows_hybrid()) {
    world.say(OLD_NODE);
    return 1;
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
    // npm starts a program through a link, which points elsewhere.
    return pathToFileURL(realpathSync(entry)).href === import.meta.url;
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
