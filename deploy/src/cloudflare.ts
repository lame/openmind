import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import { HOSTED, readHosted, type Hosted } from './settings.ts';
import { Stopped } from './stopped.ts';
import type { Ran, World } from './world.ts';

/** One account that the Cloudflare login can reach. */
export interface Account {
  readonly id: string;
  readonly name: string;
}

/** The Worker name and the account id that every Wrangler call needs. */
export interface WorkerRef {
  readonly name: string;
  readonly account: string;
}

/** What the R2 bucket of an instance is like. */
export type BucketState = 'ok' | 'missing' | 'off';

/** What is at the Worker's name in Cloudflare now. */
export type WorkerNow =
  | { readonly kind: 'none' }
  | { readonly kind: 'foreign'; readonly version_id: string }
  | {
      readonly kind: 'openmind';
      readonly version_id: string;
      readonly release: string | null;
      readonly hosted: Hosted;
      /** The last change to its Durable Object classes, where Cloudflare says it. */
      readonly migration_tag: string | null;
    };

interface Version {
  readonly bindings: readonly Binding[];
  readonly migration_tag: string | null;
}

interface Binding {
  readonly type: string;
  readonly name: string;
  readonly text: string | null;
}

interface WhoAmI {
  readonly logged_in: boolean;
  readonly accounts: readonly Account[];
}

interface LiveVersion {
  readonly version_id: string;
  readonly percentage: number;
}

function clip(text: string): string {
  const trimmed = text.trim();
  return trimmed.length > 300 ? `${trimmed.slice(0, 300)}...` : trimmed;
}

function detail(ran: Ran): string {
  const text = clip(`${ran.err}\n${ran.out}`);
  return text === '' ? 'Cloudflare gave no reason.' : text;
}

function failed(what: string, ran: Ran): Stopped {
  return new Stopped(
    `${what} ${detail(ran)} Run the command again, and ask for help if it keeps failing.`,
  );
}

function accountOf(value: Json): Account | null {
  if (!isFields(value)) {
    return null;
  }
  const id = value['id'];
  const name = value['name'];
  if (typeof id !== 'string' || typeof name !== 'string') {
    return null;
  }
  return { id, name };
}

function parseWho(ran: Ran): WhoAmI | null {
  if (ran.code !== 0) {
    return null;
  }
  const parsed = parseJson(ran.out);
  if (!isFields(parsed)) {
    return null;
  }
  const loggedIn = parsed['loggedIn'];
  const list = parsed['accounts'];
  if (typeof loggedIn !== 'boolean' || !isList(list)) {
    return null;
  }
  const accounts: Account[] = [];
  for (const item of list) {
    const account = accountOf(item);
    if (account === null) {
      return null;
    }
    accounts.push(account);
  }
  return { logged_in: loggedIn, accounts };
}

async function whoAmI(world: World): Promise<WhoAmI | null> {
  const ran = await world.wrangler(['whoami', '--json']);
  const who = parseWho(ran);
  if (who?.logged_in !== true) {
    return null;
  }
  return who;
}

async function signedIn(world: World): Promise<WhoAmI> {
  const first = await whoAmI(world);
  if (first !== null) {
    return first;
  }
  const login = await world.wrangler(['login'], { is_talk: true });
  if (login.code !== 0) {
    throw new Stopped(
      'Signing in to Cloudflare did not finish. Run npx wrangler login yourself, then try again.',
    );
  }
  const second = await whoAmI(world);
  if (second === null) {
    throw new Stopped(
      'You are not signed in to Cloudflare. Run npx wrangler login yourself, then try again.',
    );
  }
  return second;
}

function accountList(accounts: readonly Account[]): string {
  return accounts.map((account) => `  ${account.name}: ${account.id}`).join('\n');
}

function pickAccount(accounts: readonly Account[], wanted: string | undefined): string {
  if (wanted !== undefined) {
    const found = accounts.find((account) => account.id === wanted);
    if (found !== undefined) {
      return found.id;
    }
    throw new Stopped(
      `No Cloudflare account has the id ${wanted}. Choose one of these:\n${accountList(accounts)}`,
    );
  }
  if (accounts.length === 0) {
    throw new Stopped(
      'This Cloudflare login has no account. Add one in the Cloudflare dashboard, then try again.',
    );
  }
  if (accounts.length > 1) {
    throw new Stopped(
      `This Cloudflare login has more than one account. Run the command again with --account <id>, choosing one of these:\n${accountList(accounts)}`,
    );
  }
  const only = accounts[0];
  if (only === undefined) {
    throw new Stopped(
      'This Cloudflare login has no account. Add one in the Cloudflare dashboard, then try again.',
    );
  }
  return only.id;
}

/** Finds the account to work in, signing in through Wrangler once when needed. */
export async function resolveAccount(world: World, wanted: string | undefined): Promise<string> {
  const who = await signedIn(world);
  return pickAccount(who.accounts, wanted);
}

/** What to tell a person when R2 is not turned on in their account. */
export const R2_OFF_MESSAGE =
  'R2 is not turned on for this Cloudflare account. Open R2 in the Cloudflare dashboard once and turn it on, then run the same command again.';

function r2Off(): Stopped {
  return new Stopped(R2_OFF_MESSAGE);
}

/** Looks at the bucket without changing anything. */
export async function bucketState(
  world: World,
  ref: WorkerRef,
  bucket: string,
): Promise<BucketState> {
  const ran = await world.wrangler(['r2', 'bucket', 'info', bucket, '--json'], {
    account: ref.account,
  });
  if (ran.code === 0) {
    return 'ok';
  }
  const text = `${ran.out}\n${ran.err}`;
  if (text.includes('10042')) {
    return 'off';
  }
  if (text.includes('10006')) {
    return 'missing';
  }
  throw failed(`Could not look at the bucket ${bucket}.`, ran);
}

/** Who can reach a bucket from outside. Anything but a clear answer is `unknown`. */
export type BucketReach = 'private' | 'public' | 'unknown';

/** Asks whether a bucket has an address of its own, where anyone could read it. */
export async function bucketReach(
  world: World,
  ref: WorkerRef,
  bucket: string,
): Promise<BucketReach> {
  const options = { account: ref.account };
  const shared = await world.wrangler(['r2', 'bucket', 'dev-url', 'get', bucket], options);
  const own = await world.wrangler(['r2', 'bucket', 'domain', 'list', bucket], options);
  if (shared.out.includes('Public access is enabled') || /enabled:\s*Yes/.test(own.out)) {
    return 'public';
  }
  const isShut =
    shared.out.includes('Public access via the r2.dev URL is disabled') &&
    (own.out.includes('There are no custom domains') || /enabled:\s*No/.test(own.out));
  return isShut && shared.code === 0 && own.code === 0 ? 'private' : 'unknown';
}

/** Makes the bucket when it is not there yet. */
export async function ensureBucket(world: World, ref: WorkerRef, bucket: string): Promise<boolean> {
  const before = await bucketState(world, ref, bucket);
  if (before === 'ok') {
    return false;
  }
  if (before === 'off') {
    throw r2Off();
  }
  const ran = await world.wrangler(['r2', 'bucket', 'create', bucket], { account: ref.account });
  if (ran.code !== 0) {
    if (`${ran.out}\n${ran.err}`.includes('10042')) {
      throw r2Off();
    }
    throw failed(`Cloudflare did not create the bucket ${bucket}.`, ran);
  }
  return true;
}

/** Puts a short text into a bucket. The text goes over stdin. */
export async function putObject(
  world: World,
  ref: WorkerRef,
  path: string,
  text: string,
): Promise<void> {
  const ran = await world.wrangler(['r2', 'object', 'put', path, '--remote', '--pipe', '--force'], {
    stdin: text,
    account: ref.account,
  });
  if (ran.code !== 0) {
    throw failed(`Could not write ${path} in R2.`, ran);
  }
}

/** Removes an object from a bucket. One that is not there is fine. */
export async function removeObject(world: World, ref: WorkerRef, path: string): Promise<void> {
  const ran = await world.wrangler(['r2', 'object', 'delete', path, '--remote', '--force'], {
    account: ref.account,
  });
  if (ran.code !== 0) {
    throw failed(`Could not remove ${path} from R2.`, ran);
  }
}

function secretNames(parsed: Json | undefined): readonly string[] | null {
  if (!isList(parsed)) {
    return null;
  }
  const names: string[] = [];
  for (const item of parsed) {
    if (!isFields(item) || typeof item['name'] !== 'string') {
      return null;
    }
    names.push(item['name']);
  }
  return names;
}

/** The names of the secrets of the Worker. */
export async function listSecrets(world: World, ref: WorkerRef): Promise<readonly string[]> {
  const ran = await world.wrangler(['secret', 'list', '--name', ref.name, '--format', 'json'], {
    account: ref.account,
  });
  if (ran.code !== 0) {
    throw failed(`Could not read the secrets of the Worker ${ref.name}.`, ran);
  }
  const names = secretNames(parseJson(ran.out));
  if (names === null) {
    throw new Stopped(
      `Cloudflare gave a list of secrets for ${ref.name} that this tool does not understand. Run the command again.`,
    );
  }
  return names;
}

/** Sets secrets. The values go over stdin only. */
export async function putSecrets(
  world: World,
  ref: WorkerRef,
  values: Readonly<Record<string, string>>,
): Promise<void> {
  const ran = await world.wrangler(['secret', 'bulk', '--name', ref.name], {
    stdin: JSON.stringify(values),
    account: ref.account,
  });
  if (ran.code !== 0) {
    if (ran.err.includes("isn't currently deployed")) {
      throw new Stopped(
        `The Worker ${ref.name} was put back to an older version, and Cloudflare takes no secret then. Run npx openmind-host upgrade first, then this command again.`,
      );
    }
    throw new Stopped(
      `Cloudflare did not accept the secret for the Worker ${ref.name}. Check that you may change this Worker, then run the command again.`,
    );
  }
}

/** Sends the release folder to Cloudflare. */
export async function deploy(world: World, ref: WorkerRef, configPath: string): Promise<Ran> {
  const ran = await world.wrangler(['deploy', '--config', configPath], { account: ref.account });
  if (ran.code !== 0) {
    throw failed('The deploy did not finish.', ran);
  }
  return ran;
}

/** Puts an earlier version of the Worker back. */
export async function rollback(
  world: World,
  ref: WorkerRef,
  versionId: string,
  message: string,
): Promise<void> {
  const ran = await world.wrangler(
    ['rollback', versionId, '--name', ref.name, '--yes', '--message', message],
    { account: ref.account },
  );
  if (ran.code !== 0) {
    throw failed(`Cloudflare did not put version ${versionId} back.`, ran);
  }
}

function liveVersion(value: Json): LiveVersion | null {
  if (!isFields(value)) {
    return null;
  }
  const id = value['version_id'];
  const percentage = value['percentage'];
  if (typeof id !== 'string' || typeof percentage !== 'number') {
    return null;
  }
  return { version_id: id, percentage };
}

function versionsOf(text: string): readonly LiveVersion[] | null {
  const parsed = parseJson(text);
  if (!isFields(parsed) || !isList(parsed['versions'])) {
    return null;
  }
  const versions: LiveVersion[] = [];
  for (const item of parsed['versions']) {
    const version = liveVersion(item);
    if (version === null) {
      return null;
    }
    versions.push(version);
  }
  return versions;
}

function bindingOf(value: Json): Binding | null {
  if (!isFields(value)) {
    return null;
  }
  const type = value['type'];
  const name = value['name'];
  if (typeof type !== 'string' || typeof name !== 'string') {
    return null;
  }
  const text = value['text'];
  if (text !== undefined && typeof text !== 'string') {
    return null;
  }
  return { type, name, text: text ?? null };
}

function versionOf(text: string): Version | null {
  const parsed = parseJson(text);
  if (!isFields(parsed)) {
    return null;
  }
  const resources = parsed['resources'];
  if (!isFields(resources) || !isList(resources['bindings'])) {
    return null;
  }
  const bindings: Binding[] = [];
  for (const item of resources['bindings']) {
    const binding = bindingOf(item);
    if (binding === null) {
      return null;
    }
    bindings.push(binding);
  }
  const runtime = resources['script_runtime'];
  const tag = isFields(runtime) ? runtime['migration_tag'] : undefined;
  return { bindings, migration_tag: typeof tag === 'string' ? tag : null };
}

function hasBinding(bindings: readonly Binding[], type: string, name: string): boolean {
  return bindings.some((binding) => binding.type === type && binding.name === name);
}

function bindingText(bindings: readonly Binding[], name: string): string | null {
  const found = bindings.find((binding) => binding.type === 'plain_text' && binding.name === name);
  return found === undefined ? null : found.text;
}

function parseVersions(ran: Ran): readonly LiveVersion[] {
  const versions = versionsOf(ran.out);
  if (versions === null) {
    throw new Stopped(
      'Cloudflare gave a Worker status this tool does not understand. Update openmind-host, then try again.',
    );
  }
  return versions;
}

function soleLive(versions: readonly LiveVersion[], name: string): LiveVersion | null {
  const live = versions.filter((version) => version.percentage > 0);
  if (live.length > 1) {
    throw new Stopped(
      `More than one version of the Worker ${name} is live at once. In the Cloudflare dashboard, leave one version running, then try again.`,
    );
  }
  if (live.length === 1) {
    return live[0] ?? null;
  }
  return versions[0] ?? null;
}

function openmindNow(version: Version, versionId: string): WorkerNow {
  const { bindings } = version;
  const isOpenmind =
    hasBinding(bindings, 'durable_object_namespace', 'COMPANY_STORE') &&
    hasBinding(bindings, 'plain_text', HOSTED);
  if (!isOpenmind) {
    return { kind: 'foreign', version_id: versionId };
  }
  const hostedText = bindingText(bindings, HOSTED);
  if (hostedText === null) {
    throw new Stopped(
      'The Worker has a HOSTED binding that holds no text. Check the Worker in the Cloudflare dashboard, then try again.',
    );
  }
  return {
    kind: 'openmind',
    version_id: versionId,
    release: bindingText(bindings, 'RELEASE'),
    hosted: readHosted(hostedText),
    migration_tag: version.migration_tag,
  };
}

async function versionFor(world: World, ref: WorkerRef, versionId: string): Promise<Version> {
  const ran = await world.wrangler(['versions', 'view', versionId, '--name', ref.name, '--json'], {
    account: ref.account,
  });
  if (ran.code !== 0) {
    throw failed(`Could not read version ${versionId} of the Worker ${ref.name}.`, ran);
  }
  const version = versionOf(ran.out);
  if (version === null) {
    throw new Stopped(
      `Cloudflare gave the settings of version ${versionId} in a form this tool does not understand. Update openmind-host, then try again.`,
    );
  }
  return version;
}

/** Finds the Worker and, when it is one, reads the version and HOSTED that run now. */
export async function currentWorker(world: World, ref: WorkerRef): Promise<WorkerNow> {
  const ran = await world.wrangler(['deployments', 'status', '--name', ref.name, '--json'], {
    account: ref.account,
  });
  if (ran.code !== 0) {
    if (`${ran.out}\n${ran.err}`.includes('10007')) {
      return { kind: 'none' };
    }
    throw failed(`Could not look at the Worker ${ref.name}.`, ran);
  }
  const versions = parseVersions(ran);
  const live = soleLive(versions, ref.name);
  if (live === null) {
    return { kind: 'none' };
  }
  return openmindNow(await versionFor(world, ref, live.version_id), live.version_id);
}

/** Turns a Field of the config into the object that will be written to disk. */
export function configText(config: Fields): string {
  return `${JSON.stringify(config, null, 2)}\n`;
}
