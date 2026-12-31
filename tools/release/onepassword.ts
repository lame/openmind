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

function startError(error: Error): BrokenRelease {
  const code = 'code' in error && typeof error.code === 'string' ? error.code : 'unknown';
  if (code === 'ENOENT') {
    return new BrokenRelease(
      `1Password's command line tool \`op\` is not installed. Install it from ${INSTALL}`,
    );
  }
  return new BrokenRelease(`Could not start 1Password's \`op\` tool (${code}).`);
}

/** Runs 1Password's command line tool `op`. */
export function runOp(args: readonly string[], input: string): Said {
  const result = spawnSync('op', args, { input, encoding: 'utf8', stdio: 'pipe' });
  if (result.error !== undefined) {
    throw startError(result.error);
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

function hidden(text: string, secret: string): string {
  return secret === '' ? text : text.split(secret).join('[hidden]');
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
  if (said.status !== 0) {
    throw new BrokenRelease(
      `1Password could not create the item: ${hidden(said.stderr.trim(), seedText)}`,
    );
  }
  const ids = itemIds(said.stdout);
  if (ids === null) {
    throw new BrokenRelease(
      '1Password may have made the item, but its answer could not be read. Look in 1Password and delete it before trying again.',
    );
  }
  return `op://${ids.vault}/${ids.item}/seed`;
}

/** Reads the seed text behind a 1Password reference. */
export function readSeedItem(reference: string, op: Op = runOp): string {
  const said = op(['read', '--no-newline', '--cache=false', reference], '');
  if (said.status !== 0) {
    throw new BrokenRelease(`1Password could not read the seed: ${said.stderr.trim()}`);
  }
  return said.stdout;
}
