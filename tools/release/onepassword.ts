import { spawnSync } from 'node:child_process';
import { BrokenRelease } from '../../deploy/src/broken.ts';
import { isFields, parseJson } from '../../deploy/src/json.ts';

/** What the 1Password command line said. */
export interface Said {
  readonly status: number | null;
  readonly stdout: string;
  readonly stderr: string;
}

/** Runs 1Password's command line with some arguments and standard input. */
export type Op = (args: readonly string[], input: string) => Said;

interface Target {
  readonly vault: string;
  readonly title: string;
}

interface ItemIds {
  readonly item: string;
  readonly vault: string;
}

const ID = /^[a-z0-9]{26}$/u;
const TARGET = /^op:\/\/([^/]+)\/([^/]+)$/u;
const INSTALL = 'https://www.1password.dev/cli/get-started/';
const MAY_EXIST =
  '1Password may have made the item, but its answer could not be read. Look in 1Password and delete it before trying again.';

// The first three send the key to another place without asking its owner.
const REMOVED_ENV = new Set([
  'OP_CONNECT_HOST',
  'OP_CONNECT_TOKEN',
  'OP_SERVICE_ACCOUNT_TOKEN',
  'OP_DEBUG',
  'OP_FORMAT',
]);

/** The environment for `op`, without the settings that would send the key elsewhere. */
export function opEnvironment(env: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  const result: NodeJS.ProcessEnv = {};
  for (const [key, value] of Object.entries(env)) {
    if (!REMOVED_ENV.has(key.toUpperCase())) {
      result[key] = value;
    }
  }
  return result;
}

// What a shell answers when it can't find a command, can't run it, or a signal ended it.
const NOT_FOUND = 127;
const NOT_ALLOWED = 126;
const SIGNALS = 128;

function checkStarted(status: number | null): void {
  if (status === NOT_FOUND) {
    throw new BrokenRelease(
      `1Password's command line tool \`op\` is not installed. Install it from ${INSTALL}`,
    );
  }
  if (status === NOT_ALLOWED) {
    throw new BrokenRelease("Could not start 1Password's `op` tool: it may not be run.");
  }
}

/** Runs 1Password's command line tool `op`. */
export function runOp(args: readonly string[], input: string): Said {
  const debug = process.env['NODE_DEBUG'];
  if (debug !== undefined && debug !== '') {
    throw new BrokenRelease(
      'NODE_DEBUG is set, so Node would print what goes to 1Password. Run `unset NODE_DEBUG` first.',
    );
  }
  // `op` reads its input only from a real pipe. Node gives a child a socket, so `cat` stands between.
  // `command` and `exec` pass over functions of the same names that a person's shell exports. With
  // `exec`, every shell tells a program that may not be run from one that isn't there.
  const result = spawnSync('/bin/sh', ['-c', 'command cat | exec op "$@"', 'op', ...args], {
    input,
    encoding: 'utf8',
    stdio: 'pipe',
    env: opEnvironment(process.env),
  });
  if (result.error !== undefined && 'code' in result.error && result.error.code === 'ENOENT') {
    throw new BrokenRelease('1Password can be used here only on a Mac or on Linux.');
  }
  checkStarted(result.status);
  if (result.error !== undefined || result.status === null || result.status > SIGNALS) {
    return { status: null, stdout: '', stderr: '' };
  }
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

/** True when the text names something in 1Password. */
export function isReference(text: string): boolean {
  return text.startsWith('op://');
}

function targetParts(target: string): Target {
  const [, vault, title] = TARGET.exec(target) ?? [];
  if (vault === undefined || title === undefined) {
    throw new BrokenRelease('The 1Password target must look like op://vault/title.');
  }
  return { vault, title };
}

/** Replaces every occurrence of a secret in some text. */
export function hidden(text: string, secret: string): string {
  return text.split(secret).join('[hidden]');
}

function itemIds(raw: string): ItemIds | null {
  const parsed = parseJson(raw);
  if (!isFields(parsed)) {
    return null;
  }
  const item = parsed['id'];
  const vault = parsed['vault'];
  if (!isFields(vault)) {
    return null;
  }
  const vaultId = vault['id'];
  if (typeof item !== 'string' || typeof vaultId !== 'string') {
    return null;
  }
  if (!ID.test(item) || !ID.test(vaultId)) {
    return null;
  }
  return { item, vault: vaultId };
}

/** Makes a signing seed as a 1Password item and returns its reference. */
export function createSeed(target: string, seed: Uint8Array, op: Op = runOp): string {
  const { vault, title } = targetParts(target);
  const seedText = Buffer.from(seed).toString('base64url');
  const item = {
    title,
    category: 'SECURE_NOTE',
    fields: [{ id: 'seed', type: 'CONCEALED', label: 'seed', value: seedText }],
  };
  const args = ['item', 'create', '-', `--vault=${vault}`, '--format=json', '--cache=false'];
  const said = op(args, JSON.stringify(item));
  if (said.status === null) {
    throw new BrokenRelease(MAY_EXIST);
  }
  if (said.status !== 0) {
    throw new BrokenRelease(
      `1Password could not create the item: ${hidden(said.stderr.trim(), seedText)}`,
    );
  }
  const ids = itemIds(said.stdout);
  if (ids === null) {
    throw new BrokenRelease(MAY_EXIST);
  }
  return `op://${ids.vault}/${ids.item}/seed`;
}

/** Reads the seed text behind a 1Password reference. */
export function readSeedItem(reference: string, op: Op = runOp): string {
  const said = op(['read', '--no-newline', '--cache=false', reference], '');
  if (said.status === null) {
    throw new BrokenRelease("1Password's `op` was stopped before it answered.");
  }
  if (said.status !== 0) {
    throw new BrokenRelease(`1Password could not read the seed: ${said.stderr.trim()}`);
  }
  return said.stdout;
}
