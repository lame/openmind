import { createHash, hkdfSync } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname } from 'node:path';
import type { Moving } from './door.ts';
import type { MoveNewState } from './move-door.ts';
import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import type { KeyExchange } from './key-exchange.ts';
import { httpBase, readHosted, type Hosted } from './settings.ts';
import { Stopped } from './stopped.ts';
import type { Files } from './tar.ts';
import {
  createMoveFake,
  type MoveFake,
  type MoveReportSetup,
  type MoveTarget,
  type MoveWhat,
  type OldMoveSetup,
} from './testing-move.ts';
import type { WayBack } from './way-back.ts';
import type { AskAnswer, AskRequest, Ran, World, WranglerMore } from './world.ts';

export type { MoveReportSetup, MoveWhat, OldMoveSetup } from './testing-move.ts';

const START_CLOCK = Date.UTC(2026, 11, 26, 12, 0, 0);
const STATE_PATH = '/api/upkeep/state';
const BACKUP_PATH = '/api/upkeep/backup';
const KEY_LENGTH = 43;

/** Thrown when the fake is told to stop after a number of calls. */
export class CutOff extends Error {}

/** One Cloudflare account that the made-up login can reach. */
export interface FakeAccount {
  readonly id: string;
  readonly name: string;
}

/** Who reaches the made-up bucket: nobody, or anyone at an address of its own. */
export type Reach = 'nobody' | 'shared' | 'domain' | 'closed domain' | 'broken';

/** What the made-up Cloudflare begins with. */
export interface FakeOptions {
  readonly accounts?: readonly FakeAccount[];
  readonly signed_in?: boolean;
  readonly login_succeeds?: boolean;
  readonly r2_on?: boolean;
  readonly buckets?: readonly string[];
  /** What the person types, in order. */
  readonly typed?: readonly string[];
  /** Host names that lead somewhere already. */
  readonly taken?: readonly string[];
  /** No name server can be asked from here. */
  readonly hears_no_names?: boolean;
}

/** What the fake knows about one release's database steps. */
export interface ReleaseInfo {
  readonly schema_version?: number;
  readonly readable_from?: number;
  readonly fail_migration?: string;
}

/** How the fake starts one instance. */
export interface InstanceSetup {
  readonly release: string;
  readonly hosted?: Hosted;
  readonly secrets?: Readonly<Record<string, string>>;
  readonly is_set_up?: boolean;
  readonly sends_email?: boolean;
  readonly backup?: BackupSetup;
  readonly moving?: Moving | null;
}

/** How the fake answers a backup request. */
export interface BackupSetup {
  readonly mode?: 'ok' | 'fail' | 'swallow';
  readonly failed_tries?: number;
  readonly newest_good_at?: string | null;
  readonly is_failing?: boolean;
}

/** One call of Wrangler, as the fake saw it. */
export interface FakeCall {
  readonly args: readonly string[];
  readonly stdin: string | null;
  readonly account: string | null;
  readonly is_talk: boolean;
}

/** One thing that happened, in order, so tests can check what came before what. */
export type FakeEvent =
  | { readonly kind: 'say'; readonly line: string }
  | {
      readonly kind: 'wrangler';
      readonly args: readonly string[];
      readonly stdin: string | null;
      readonly account: string | null;
      readonly is_talk: boolean;
    }
  | {
      readonly kind: 'ask';
      readonly address: string;
      readonly key: string | null;
      readonly body: string | null;
    }
  | { readonly kind: 'download'; readonly address: string }
  | { readonly kind: 'read'; readonly path: string }
  | { readonly kind: 'write'; readonly path: string };

export interface FakeAsk {
  readonly address: string;
  readonly method: string;
  readonly key: string | null;
  readonly body: string | null;
}

interface FakeBinding {
  readonly type: string;
  readonly name: string;
  readonly text: string | null;
}

interface LiveVersion {
  readonly version_id: string;
  readonly percentage: number;
}

interface FakeVersion {
  readonly id: string;
  readonly release: string;
  readonly hosted: Hosted;
  readonly openmind: boolean;
  readonly bindings: readonly FakeBinding[];
  /** As at Cloudflare, each version has the secrets of its own time. */
  readonly secrets: ReadonlyMap<string, string>;
  readonly migration_tag: string;
}

interface BackupState {
  newest_good_at: string | null;
  newest_good_id: string | null;
  is_failing: boolean;
  is_running: boolean;
  failed_tries: number;
  mode: 'ok' | 'fail' | 'swallow';
  asks: number;
  swallow_seen: number;
}

interface FakeWorker {
  readonly name: string;
  openmind: boolean;
  readonly versions: Map<string, FakeVersion>;
  current_id: string | null;
  /** The addresses at Cloudflare that lead to it. */
  addresses: Set<string>;
  is_set_up: boolean;
  sends_email: boolean;
  moving: Moving | null;
  backup: BackupState;
  db: { steps: number; oldest: number };
  way_back: WayBack | null;
  live: readonly LiveVersion[] | null;
}

interface FakeState {
  readonly accounts: FakeAccount[];
  signed_in: boolean;
  readonly login_succeeds: boolean;
  readonly r2_on: boolean;
  reach: Reach;
  knows_hybrid: boolean;
  key_exchange: KeyExchange;
  readonly buckets: Set<string>;
  readonly objects: Map<string, string>;
  readonly object_times: Map<string, number>;
  readonly broken: Map<string, string>;
  half_deploys: string | null;
  readonly workers: Map<string, FakeWorker>;
  readonly move: MoveFake;
  readonly releases: Map<string, ReleaseInfo>;
  readonly files: Map<string, Uint8Array>;
  readonly http: Map<string, AskAnswer | null>;
  readonly downloads: Map<string, Uint8Array | null>;
  readonly silent: Set<string>;
  readonly folders: Map<string, Files>;
  readonly trees: Map<string, Files>;
  next_folder: number;
  next_version: number;
  next_backup: number;
  clock: number;
  cutoff: number | null;
  external: number;
  rand: number;
  readonly lines: string[];
  readonly events: FakeEvent[];
  readonly wranglerCalls: FakeCall[];
  readonly askCalls: FakeAsk[];
  readonly typed: string[];
  readonly taken: ReadonlySet<string>;
  readonly hears_no_names: boolean;
  readonly regions: (string | null)[];
}

/** The made-up Cloudflare that tests drive without any network or Wrangler. */
export interface FakeCloudflare extends World {
  readonly lines: string[];
  readonly events: FakeEvent[];
  readonly wranglerCalls: FakeCall[];
  readonly askCalls: FakeAsk[];
  cutOffAfter(calls: number | null): void;
  externalCalls(): number;
  setSignedIn(value: boolean): void;
  registerRelease(version: string, info: ReleaseInfo): void;
  addForeignWorker(name: string): void;
  addInstance(name: string, setup: InstanceSetup): string;
  setFile(path: string, content: string | Uint8Array): void;
  setFolder(path: string, files: Files): void;
  folder(path: string): Files;
  setHttp(address: string, response: AskAnswer | null): void;
  setDownload(address: string, bytes: Uint8Array | null): void;
  setBackup(name: string, setup: BackupSetup): void;
  /** Says who reaches the bucket. */
  setReach(reach: Reach): void;
  /** Makes this computer one with an older Node. */
  forgetHybrid(): void;
  /** Says how the instance agrees on the key of a connection. */
  setKeyExchange(seen: KeyExchange): void;
  silenceRelease(version: string): void;
  rootKeyName(root: string): string;
  setOldMove(setup: OldMoveSetup): void;
  setOldMoved(value: boolean): void;
  silenceNextMove(what: MoveWhat): void;
  setRehearsalFault(fault: string | null): void;
  setGoingFault(fault: string | null): void;
  setMoveReport(setup: MoveReportSetup): void;
  setMoveEmailCode(code: string): void;
  moveCode(name?: string): string | null;
  moveState(name?: string): string | null;
  setMoveState(name: string, state: MoveNewState): void;
  moveBeginCount(): number;
  moveTakeCount(): number;
  isSetUp(name: string): boolean;
  advance(ms: number): void;
  clearTyped(): void;
  /** Takes away the way to a Worker, as when its route is deleted. */
  loseAddress(name: string): void;
  /** From now on each call that begins so fails with this text. */
  breakCommand(start: string, says: string | null): void;
  /** The next deploys upload the version, and then fail with this text. */
  breakAfterDeploy(says: string): void;
  objects(): readonly string[];
  setLiveVersions(name: string, versions: readonly LiveVersion[]): void;
  buckets(): readonly string[];
  secretNames(name: string): readonly string[];
  secretValue(name: string, key: string): string | undefined;
  current(
    name: string,
  ): { readonly release: string; readonly hosted: Hosted; readonly version_id: string } | null;
  versionIds(name: string): readonly string[];
  isForeign(name: string): boolean;
  deployCount(): number;
  /** The region that each deploy asked for, or null. */
  regions(): readonly (string | null)[];
  /** The person types these lines, in order. */
  type(...lines: string[]): void;
}

function touch(state: FakeState): void {
  if (state.cutoff !== null && state.external >= state.cutoff) {
    throw new CutOff(`The fake Cloudflare was cut off after ${state.cutoff} outside calls.`);
  }
  state.external += 1;
}

function ok(out: string): Ran {
  return { code: 0, out, err: '', deployed_to: [] };
}

function fail(code: number, err: string): Ran {
  return { code, out: '', err, deployed_to: [] };
}

function iso(ms: number): string {
  return new Date(ms).toISOString();
}

function fieldsOf(value: Json | undefined): Fields | null {
  return isFields(value) ? value : null;
}

function stringField(fields: Fields, key: string): string | null {
  const value = fields[key];
  return typeof value === 'string' ? value : null;
}

function flagValue(args: readonly string[], flag: string): string | null {
  const at = args.indexOf(flag);
  if (at === -1) {
    return null;
  }
  return args[at + 1] ?? null;
}

function accountProblem(state: FakeState, more: WranglerMore | undefined): string | null {
  if (more?.account === undefined) {
    return state.accounts.length > 1 ? 'This account has more than one Cloudflare account.' : null;
  }
  if (state.accounts.some((account) => account.id === more.account)) {
    return null;
  }
  return `There is no account with the id ${more.account}.`;
}

function handleWhoami(state: FakeState): Ran {
  if (!state.signed_in) {
    return fail(1, 'You are not signed in.');
  }
  const accounts = state.accounts.map((account) => ({
    id: account.id,
    name: account.name,
    email: 'owner@example.com',
  }));
  return ok(JSON.stringify({ loggedIn: true, accounts, email: 'owner@example.com' }));
}

function handleLogin(state: FakeState, more: WranglerMore | undefined): Ran {
  if (more?.is_talk !== true) {
    return fail(1, 'The fake login must inherit the terminal.');
  }
  if (state.login_succeeds) {
    state.signed_in = true;
    return ok('');
  }
  return fail(1, 'The login did not finish.');
}

function handleObject(state: FakeState, args: readonly string[], stdin: string): Ran {
  const path = args[3] ?? '';
  if (!args.includes('--remote')) {
    return fail(1, 'Without --remote, Wrangler only writes on this computer.');
  }
  if (!state.buckets.has(path.slice(0, path.indexOf('/')))) {
    return fail(1, 'The bucket does not exist (code 10006).');
  }
  if (args[2] === 'put') {
    state.objects.set(path, stdin);
    state.object_times.set(path, state.clock);
  } else {
    state.objects.delete(path);
    state.object_times.delete(path);
  }
  return ok('');
}

/** In the words of Wrangler 4.177. */
function handleReach(state: FakeState, args: readonly string[]): Ran {
  const action = args.slice(2, 4).join(' ');
  if (action === 'dev-url get') {
    return ok(
      state.reach === 'shared'
        ? "Public access is enabled at 'https://pub-made-up.r2.dev'."
        : 'Public access via the r2.dev URL is disabled.',
    );
  }
  if (action === 'domain list') {
    if (state.reach === 'broken') {
      return fail(1, 'A made-up fault (code 10000).');
    }
    if (state.reach === 'domain' || state.reach === 'closed domain') {
      const enabled = state.reach === 'domain' ? 'Yes' : 'No';
      return ok(`domain:            files.example.com\nenabled:           ${enabled}`);
    }
    return ok('There are no custom domains connected to this bucket.');
  }
  return fail(1, `The fake does not know r2 bucket ${action}.`);
}

function handleR2(state: FakeState, args: readonly string[], stdin: string): Ran {
  if (!state.r2_on) {
    return fail(1, 'R2 is not enabled for this account (code 10042).');
  }
  if (args[1] === 'object') {
    return handleObject(state, args, stdin);
  }
  const action = args[2] ?? '';
  const bucket = args[3] ?? '';
  if (action === 'info') {
    if (state.buckets.has(bucket)) {
      return ok(JSON.stringify({ name: bucket }));
    }
    return fail(1, 'The bucket does not exist (code 10006).');
  }
  if (action === 'create') {
    if (state.buckets.has(bucket)) {
      return fail(1, 'The bucket already exists (code 10004).');
    }
    state.buckets.add(bucket);
    return ok('');
  }
  return handleReach(state, args);
}

function secretsWith(
  before: ReadonlyMap<string, string>,
  stdin: string,
): ReadonlyMap<string, string> | null {
  const parsed = parseJson(stdin);
  if (!isFields(parsed)) {
    return null;
  }
  const secrets = new Map(before);
  for (const [name, value] of Object.entries(parsed)) {
    if (typeof value !== 'string') {
      return null;
    }
    secrets.set(name, value);
  }
  return secrets;
}

function versionNow(worker: FakeWorker): FakeVersion | undefined {
  return worker.current_id === null ? undefined : worker.versions.get(worker.current_id);
}

/** A change of a secret makes a new version. Cloudflare refuses it unless the newest one runs. */
function changeSecrets(state: FakeState, worker: FakeWorker, stdin: string): Ran {
  const now = versionNow(worker);
  if (now === undefined || [...worker.versions.keys()].at(-1) !== now.id) {
    return fail(
      1,
      "Secret edit failed. You attempted to modify a secret, but the latest version of your Worker isn't currently deployed.",
    );
  }
  const secrets = secretsWith(now.secrets, stdin);
  if (secrets === null) {
    return fail(1, 'The secrets were not a JSON object of texts.');
  }
  addVersion(state, worker, { ...now, secrets });
  return ok('');
}

function addVersion(state: FakeState, worker: FakeWorker, version: FakeVersion): string {
  const id = `v${state.next_version}`;
  state.next_version += 1;
  worker.versions.set(id, { ...version, id });
  worker.current_id = id;
  return id;
}

function handleSecret(state: FakeState, args: readonly string[], stdin: string): Ran {
  const action = args[1] ?? '';
  const worker = state.workers.get(flagValue(args, '--name') ?? '');
  if (worker === undefined) {
    return fail(1, 'The Worker does not exist (code 10007).');
  }
  if (action === 'list') {
    const names = versionNow(worker)?.secrets.keys() ?? [];
    return ok(JSON.stringify([...names].map((name) => ({ name }))));
  }
  if (action === 'bulk') {
    return changeSecrets(state, worker, stdin);
  }
  return fail(1, `The fake does not know secret ${action}.`);
}

function handleDeployments(state: FakeState, args: readonly string[]): Ran {
  const name = flagValue(args, '--name') ?? '';
  const worker = state.workers.get(name);
  if (worker === undefined) {
    return fail(1, 'The Worker does not exist (code 10007).');
  }
  if (worker.live !== null) {
    return ok(JSON.stringify({ versions: worker.live }));
  }
  if (worker.current_id === null) {
    return ok(JSON.stringify({ versions: [] }));
  }
  return ok(JSON.stringify({ versions: [{ version_id: worker.current_id, percentage: 100 }] }));
}

function bindingJson(binding: FakeBinding): Json {
  const result: Record<string, Json> = { type: binding.type, name: binding.name };
  if (binding.text !== null) {
    result['text'] = binding.text;
  }
  return result;
}

function handleVersionsView(state: FakeState, args: readonly string[]): Ran {
  const versionId = args[2] ?? '';
  const name = flagValue(args, '--name') ?? '';
  const version = state.workers.get(name)?.versions.get(versionId);
  if (version === undefined) {
    return fail(1, 'The version does not exist.');
  }
  const bindings = version.bindings.map(bindingJson);
  const script_runtime = { migration_tag: version.migration_tag };
  return ok(JSON.stringify({ resources: { bindings, script_runtime } }));
}

interface DeployConfig {
  readonly name: string;
  readonly main: string;
  readonly assets: string;
  readonly bucket: string;
  readonly release: string;
  readonly hosted: Hosted;
  readonly migration_tag: string;
}

function tagOf(parsed: Fields): string {
  const migrations = parsed['migrations'];
  const last = fieldsOf(isList(migrations) ? migrations.at(-1) : undefined);
  return (last === null ? null : stringField(last, 'tag')) ?? 'v1';
}

function bucketNameOf(worker: Fields): string | null {
  const buckets = worker['r2_buckets'];
  if (!isList(buckets)) {
    return null;
  }
  for (const entry of buckets) {
    const fields = fieldsOf(entry);
    if (fields?.['binding'] === 'FILES') {
      return stringField(fields, 'bucket_name');
    }
  }
  return null;
}

interface ConfigBase {
  readonly name: string;
  readonly main: string;
  readonly assets: string;
  readonly bucket: string;
}

interface ConfigVars {
  readonly release: string;
  readonly hostedText: string;
}

function configBase(parsed: Fields): ConfigBase | null {
  const name = stringField(parsed, 'name');
  const main = stringField(parsed, 'main');
  const assets = fieldsOf(parsed['assets']);
  const directory = assets === null ? null : stringField(assets, 'directory');
  const bucket = bucketNameOf(parsed);
  if (name === null || main === null || directory === null || bucket === null) {
    return null;
  }
  return { name, main, assets: directory, bucket };
}

function configVars(parsed: Fields): ConfigVars | null {
  const vars = fieldsOf(parsed['vars']);
  if (vars === null) {
    return null;
  }
  const release = stringField(vars, 'RELEASE');
  const hostedText = stringField(vars, 'HOSTED');
  if (release === null || hostedText === null) {
    return null;
  }
  return { release, hostedText };
}

function regionIn(text: string): string | null {
  const parsed = parseJson(text);
  const vars = isFields(parsed) ? fieldsOf(parsed['vars']) : null;
  return vars === null ? null : stringField(vars, 'NEAR');
}

function configFromText(text: string): DeployConfig {
  const parsed = parseJson(text);
  if (!isFields(parsed)) {
    throw new Error('The fake deploy config is not a JSON object.');
  }
  const base = configBase(parsed);
  const vars = configVars(parsed);
  if (base === null || vars === null) {
    throw new Error('The fake deploy config is missing one of its required fields.');
  }
  const hosted = readHosted(vars.hostedText);
  if (hosted.bucket !== base.bucket) {
    throw new Error('The fake deploy config names two different buckets.');
  }
  return { ...base, release: vars.release, hosted, migration_tag: tagOf(parsed) };
}

function checkDeployFolder(files: Files, config: DeployConfig): void {
  if (!files.has(config.main)) {
    throw new Error(`The deploy config names ${config.main}, which is not in the folder.`);
  }
  const prefix = `${config.assets}/`;
  const hasAsset = [...files.keys()].some((path) => path.startsWith(prefix));
  if (!hasAsset) {
    throw new Error(`The deploy config names the folder ${config.assets}, which holds no file.`);
  }
}

function openmindBindings(release: string, hosted: Hosted): readonly FakeBinding[] {
  return [
    { type: 'durable_object_namespace', name: 'COMPANY_STORE', text: null },
    { type: 'plain_text', name: 'RELEASE', text: release },
    { type: 'plain_text', name: 'HOSTED', text: JSON.stringify(hosted) },
  ];
}

function newWorker(name: string): FakeWorker {
  return {
    name,
    openmind: true,
    versions: new Map(),
    current_id: null,
    addresses: new Set(),
    is_set_up: false,
    sends_email: false,
    moving: null,
    backup: {
      newest_good_at: null,
      newest_good_id: null,
      is_failing: false,
      is_running: false,
      failed_tries: 0,
      mode: 'ok',
      asks: 0,
      swallow_seen: 0,
    },
    db: { steps: 0, oldest: 0 },
    way_back: null,
    live: null,
  };
}

function deployedTarget(name: string): string {
  return `https://${name}.made-up.workers.dev`;
}

function deployConfig(state: FakeState, args: readonly string[]): DeployConfig {
  const configPath = flagValue(args, '--config') ?? '';
  const folder = dirname(configPath);
  const configFile = configPath.slice(folder.length + 1);
  const files = state.folders.get(folder);
  if (files === undefined) {
    throw new Error(`The fake deploy could not find the folder ${folder}.`);
  }
  const bytes = files.get(configFile);
  if (bytes === undefined) {
    throw new Error(`The fake deploy could not find ${configPath}.`);
  }
  const text = new TextDecoder().decode(bytes);
  const config = configFromText(text);
  state.regions.push(regionIn(text));
  checkDeployFolder(files, config);
  if (!state.buckets.has(config.bucket)) {
    throw new Error(`The deploy names the bucket ${config.bucket}, which is not there.`);
  }
  return config;
}

function handleDeploy(state: FakeState, args: readonly string[]): Ran {
  const config = deployConfig(state, args);
  const existing = state.workers.get(config.name);
  if (existing !== undefined && !existing.openmind) {
    throw new Error('The fake refuses to deploy over a Worker that is not an Openmind.');
  }
  const worker = existing ?? newWorker(config.name);
  state.workers.set(config.name, worker);
  addVersion(state, worker, {
    id: '',
    release: config.release,
    hosted: config.hosted,
    openmind: true,
    bindings: openmindBindings(config.release, config.hosted),
    secrets: versionNow(worker)?.secrets ?? new Map(),
    migration_tag: config.migration_tag,
  });
  const target = config.hosted.domain ?? deployedTarget(config.name);
  worker.addresses = new Set([httpBase(target)]);
  if (state.half_deploys !== null) {
    return fail(1, state.half_deploys);
  }
  return { code: 0, out: '', err: '', deployed_to: [target] };
}

function handleRollback(state: FakeState, args: readonly string[]): Ran {
  const versionId = args[1] ?? '';
  const name = flagValue(args, '--name') ?? '';
  const worker = state.workers.get(name);
  if (worker === undefined) {
    return fail(1, 'The version does not exist.');
  }
  const version = worker.versions.get(versionId);
  if (version === undefined) {
    return fail(1, 'The version does not exist.');
  }
  if (version.migration_tag !== versionNow(worker)?.migration_tag) {
    return fail(1, 'A Durable Object migration lies between the two versions.');
  }
  worker.current_id = versionId;
  return ok('');
}

function dispatchWrangler(state: FakeState, args: readonly string[], stdin: string): Ran {
  const command = args[0] ?? '';
  for (const [start, says] of state.broken) {
    if (args.join(' ').startsWith(start)) {
      return fail(1, says);
    }
  }
  if (command === 'r2') {
    return handleR2(state, args, stdin);
  }
  if (command === 'secret') {
    return handleSecret(state, args, stdin);
  }
  if (command === 'deployments') {
    return handleDeployments(state, args);
  }
  if (command === 'versions') {
    return handleVersionsView(state, args);
  }
  if (command === 'deploy') {
    return handleDeploy(state, args);
  }
  if (command === 'rollback') {
    return handleRollback(state, args);
  }
  return fail(1, `The fake does not know the wrangler command ${command}.`);
}

function handleWrangler(
  state: FakeState,
  args: readonly string[],
  more: WranglerMore | undefined,
): Ran {
  const command = args[0] ?? '';
  if (command === 'whoami') {
    return handleWhoami(state);
  }
  if (command === 'login') {
    return handleLogin(state, more);
  }
  const problem = accountProblem(state, more);
  if (problem !== null) {
    return fail(1, problem);
  }
  return dispatchWrangler(state, args, more?.stdin ?? '');
}

interface DbAnswer {
  readonly database: 'ready' | 'refused';
  readonly fault: string | null;
  readonly steps_here: number | null;
  readonly steps_known: number;
}

function releaseInfo(state: FakeState, release: string): ReleaseInfo {
  return state.releases.get(release) ?? {};
}

function dbStateFor(worker: FakeWorker, info: ReleaseInfo, now: number): DbAnswer {
  const known = info.schema_version ?? 1;
  const readable = info.readable_from ?? known;
  if (info.fail_migration !== undefined) {
    return {
      database: 'refused',
      fault: info.fail_migration,
      steps_here: null,
      steps_known: known,
    };
  }
  if (known > worker.db.steps) {
    worker.way_back = { bookmark: `before-step-${worker.db.steps + 1}`, at_ms: now };
    worker.db.steps = known;
    worker.db.oldest = Math.min(known, readable);
  }
  if (worker.db.steps > known && worker.db.oldest > known) {
    return {
      database: 'refused',
      fault: `the database has step ${worker.db.steps}, which this release lacks`,
      steps_here: null,
      steps_known: known,
    };
  }
  return { database: 'ready', fault: null, steps_here: worker.db.steps, steps_known: known };
}

function backupJson(backup: BackupState): Json {
  return {
    newest_good_at: backup.newest_good_at,
    newest_good_id: backup.newest_good_id,
    is_failing: backup.is_failing,
    is_running: backup.is_running,
    failed_tries: backup.failed_tries,
  };
}

function rootKeyName(root: string | undefined): string | null {
  if (root === undefined || root === '') {
    return null;
  }
  const bytes = Buffer.from(root, 'base64url');
  const name = hkdfSync('sha256', bytes, 'openmind', 'name of the root key', 16);
  return Buffer.from(name).toString('base64url');
}

function keyNameOf(root: string): string {
  const name = rootKeyName(root);
  if (name === null) {
    throw new Error('A root secret is needed for this name.');
  }
  return name;
}

function ledgerToBody(secrets: ReadonlyMap<string, string>) {
  const [bucket = null, region = null, key_id = null] = [
    secrets.get('LEDGER_BUCKET'),
    secrets.get('LEDGER_REGION'),
    secrets.get('LEDGER_KEY_ID'),
  ];
  return bucket === null ? null : { bucket, region, key_id };
}

/** On as soon as its settings are there. */
function ledgerBody(secrets: ReadonlyMap<string, string>) {
  const bucket = secrets.get('LEDGER_BUCKET');
  // A real bucket has no capitals in its name.
  const is_set = bucket === undefined ? 'off' : /[A-Z]/u.test(bucket) ? 'wrong' : 'on';
  const isFine = { is_late: false, is_copy_late: false, is_off: false, proof: 'good' };
  return { is_set, ...isFine, arrived_at: null, copied_at: null, proven_at: null };
}

function stateBody(
  state: FakeState,
  worker: FakeWorker,
  version: FakeVersion,
  db: DbAnswer,
): string {
  const code = version.secrets.get('SETUP_CODE');
  const root = version.secrets.get('ROOT_SECRET');
  const rootKey = rootKeyName(root);
  const body = {
    release: version.release,
    database: db.database,
    fault: db.fault,
    steps_here: db.steps_here,
    steps_known: db.steps_known,
    is_set_up: db.database === 'ready' ? worker.is_set_up : null,
    has_root_key: rootKey !== null,
    ledger: ledgerBody(version.secrets),
    ledger_to: ledgerToBody(version.secrets),
    root_key: rootKey,
    has_set_up_code: code !== undefined && code.length >= 16,
    has_bucket: state.buckets.has(version.hosted.bucket),
    sends_email: worker.sends_email,
    backup: db.database === 'ready' ? backupJson(worker.backup) : null,
    moving: state.move.movingOf(worker.name) ?? worker.moving,
    way_back: worker.way_back,
  };
  return JSON.stringify(body);
}

function problem(code: string, status: number): string {
  return JSON.stringify({ code, status, reference: 'ref_test_made_up' });
}

function swallowStep(backup: BackupState): void {
  if (backup.mode !== 'swallow' || !backup.is_running) {
    return;
  }
  backup.swallow_seen += 1;
  if (backup.swallow_seen >= 2) {
    backup.is_running = false;
  }
}

function handleStateGet(state: FakeState, worker: FakeWorker, version: FakeVersion): AskAnswer {
  swallowStep(worker.backup);
  const info = releaseInfo(state, version.release);
  const db = dbStateFor(worker, info, state.clock);
  return { status: 200, body: stateBody(state, worker, version, db) };
}

function finishBackup(state: FakeState, worker: FakeWorker, askedAt: string): void {
  worker.backup.newest_good_at = askedAt;
  worker.backup.newest_good_id = `bk${state.next_backup}`;
  state.next_backup += 1;
  worker.backup.is_failing = false;
  worker.backup.failed_tries = 0;
  worker.backup.is_running = false;
}

function applyBackupAsk(state: FakeState, worker: FakeWorker): string {
  const askedAt = iso(state.clock);
  const backup = worker.backup;
  if (backup.mode === 'fail') {
    backup.is_failing = true;
    backup.failed_tries += 1;
    backup.is_running = false;
  } else if (backup.mode === 'ok') {
    finishBackup(state, worker, askedAt);
  } else {
    backup.asks += 1;
    if (backup.asks === 1) {
      backup.is_running = true;
      backup.swallow_seen = 0;
    } else {
      finishBackup(state, worker, askedAt);
    }
  }
  return askedAt;
}

function handleBackupPost(state: FakeState, worker: FakeWorker, version: FakeVersion): AskAnswer {
  const info = releaseInfo(state, version.release);
  const db = dbStateFor(worker, info, state.clock);
  if (db.database !== 'ready') {
    return { status: 503, body: problem('unavailable', 503) };
  }
  const root = version.secrets.get('ROOT_SECRET');
  if (!worker.is_set_up || root === undefined || root === '') {
    return { status: 503, body: problem('not_set_up', 503) };
  }
  const askedAt = applyBackupAsk(state, worker);
  return { status: 202, body: JSON.stringify({ asked_at: askedAt }) };
}

interface FoundWorker {
  readonly worker: FakeWorker;
  readonly version: FakeVersion;
  readonly base: string;
}

function workerForAddress(state: FakeState, address: string): FoundWorker | null {
  for (const worker of state.workers.values()) {
    if (!worker.openmind || worker.current_id === null) {
      continue;
    }
    const version = worker.versions.get(worker.current_id);
    if (version === undefined) {
      continue;
    }
    const base = [...worker.addresses].find((one) => address.startsWith(`${one}/api/upkeep/`));
    if (base !== undefined) {
      return { worker, version, base };
    }
  }
  return null;
}

const DOOR_KEY_MS = 60 * 60 * 1000;

function keyMatches(state: FakeState, version: FakeVersion, key: string | undefined): boolean {
  if (key?.length !== KEY_LENGTH) {
    return false;
  }
  const hash = createHash('sha256').update(key).digest('base64url');
  const path = `${version.hosted.bucket}/upkeep/door/${hash}`;
  if (!state.objects.has(path)) {
    return false;
  }
  const putAt = state.object_times.get(path);
  return putAt !== undefined && state.clock - putAt < DOOR_KEY_MS;
}

function moveTarget(found: FoundWorker, state: FakeState): MoveTarget {
  return {
    name: found.worker.name,
    base: found.base,
    rootSecret: found.version.secrets.get('ROOT_SECRET'),
    isSetUp: found.worker.is_set_up,
    setSetUp: (value) => {
      found.worker.is_set_up = value;
    },
    now: state.clock,
  };
}

function routeUpkeep(
  state: FakeState,
  found: FoundWorker,
  path: string,
  request: AskRequest,
): AskAnswer | null {
  if (request.method === 'GET' && path === STATE_PATH) {
    return handleStateGet(state, found.worker, found.version);
  }
  if (request.method === 'POST' && path === BACKUP_PATH) {
    return handleBackupPost(state, found.worker, found.version);
  }
  if (path.startsWith('/api/upkeep/move/')) {
    const action = path.slice('/api/upkeep/move/'.length);
    return state.move.handleNew(action, request, moveTarget(found, state));
  }
  return { status: 404, body: problem('not_found', 404) };
}

function isUpkeepPath(path: string): boolean {
  return path === STATE_PATH || path === BACKUP_PATH || path.startsWith('/api/upkeep/move/');
}

function handleUpkeepAsk(state: FakeState, address: string, request: AskRequest): AskAnswer | null {
  const found = workerForAddress(state, address);
  if (found === null) {
    return null;
  }
  if (state.silent.has(found.version.release)) {
    return null;
  }
  const path = address.slice(found.base.length);
  const notFound = { status: 404, body: problem('not_found', 404) };
  if (!isUpkeepPath(path) || !keyMatches(state, found.version, request.key)) {
    return notFound;
  }
  return routeUpkeep(state, found, path, request);
}

function fakeWrangler(
  state: FakeState,
  args: readonly string[],
  more?: WranglerMore,
): Promise<Ran> {
  touch(state);
  const call: FakeCall = {
    args: [...args],
    stdin: more?.stdin ?? null,
    account: more?.account ?? null,
    is_talk: more?.is_talk === true,
  };
  state.wranglerCalls.push(call);
  state.events.push({ kind: 'wrangler', ...call });
  return Promise.resolve(handleWrangler(state, args, more));
}

function fakeAsk(
  state: FakeState,
  address: string,
  request: AskRequest,
): Promise<AskAnswer | null> {
  touch(state);
  const body = request.body ?? null;
  state.askCalls.push({ address, method: request.method, key: request.key ?? null, body });
  state.events.push({ kind: 'ask', address, key: request.key ?? null, body });
  if (state.http.has(address)) {
    return Promise.resolve(state.http.get(address) ?? null);
  }
  const old = state.move.handleOld(address, request);
  if (old !== undefined) {
    return Promise.resolve(old);
  }
  return Promise.resolve(handleUpkeepAsk(state, address, request));
}

function fakeDownload(state: FakeState, address: string): Promise<Uint8Array | null> {
  touch(state);
  state.events.push({ kind: 'download', address });
  if (state.downloads.has(address)) {
    return Promise.resolve(state.downloads.get(address) ?? null);
  }
  return Promise.resolve(null);
}

function fakeRead(state: FakeState, path: string): Uint8Array | null {
  touch(state);
  state.events.push({ kind: 'read', path });
  const known = state.files.get(path);
  if (known !== undefined) {
    return known;
  }
  try {
    return new Uint8Array(readFileSync(path));
  } catch {
    return null;
  }
}

function fakeWrite(state: FakeState, path: string, bytes: Uint8Array): void {
  state.files.set(path, bytes);
  state.events.push({ kind: 'write', path });
}

function isIgnoredFolderPath(path: string): boolean {
  return path.split('/').some((part) => part === '.git' || part === 'node_modules');
}

function isSafeFolderPath(path: string): boolean {
  if (path === '' || path.startsWith('/') || path.includes('\\') || path.includes('\0')) {
    return false;
  }
  return path.split('/').every((part) => part !== '' && part !== '.' && part !== '..');
}

function fakeReadFolder(state: FakeState, path: string): Files {
  touch(state);
  const files = state.trees.get(path);
  if (files === undefined) {
    throw new Stopped(`The folder ${path} does not exist. Check the path after --folder.`);
  }
  return new Map([...files].filter(([entry]) => !isIgnoredFolderPath(entry)));
}

function fakeWriteFolder(state: FakeState, path: string, files: Files): void {
  touch(state);
  const before = state.trees.get(path) ?? new Map<string, Uint8Array>();
  const next = new Map<string, Uint8Array>();
  for (const [entry, bytes] of before) {
    if (isIgnoredFolderPath(entry)) {
      next.set(entry, bytes);
    }
  }
  for (const [entry, bytes] of files) {
    if (isIgnoredFolderPath(entry)) {
      continue;
    }
    if (!isSafeFolderPath(entry)) {
      throw new Stopped(`The path ${entry} is not a safe path inside the folder.`);
    }
    next.set(entry, bytes);
  }
  state.trees.set(path, next);
}

async function fakeUnpacked<T>(
  state: FakeState,
  files: Files,
  work: (folder: string) => Promise<T>,
): Promise<T> {
  touch(state);
  const folder = `/fake-tmp-${state.next_folder}`;
  state.next_folder += 1;
  state.folders.set(folder, files);
  try {
    return await work(folder);
  } finally {
    state.folders.delete(folder);
  }
}

function fakeRandom(state: FakeState, bytes: number): Uint8Array {
  const out = new Uint8Array(bytes);
  for (let at = 0; at < bytes; at += 1) {
    state.rand = (Math.imul(state.rand, 1664525) + 1013904223) >>> 0;
    out[at] = state.rand & 0xff;
  }
  return out;
}

function fakeNow(state: FakeState): number {
  return state.clock;
}

async function fakeWait(state: FakeState, ms: number): Promise<void> {
  state.clock += ms;
  await Promise.resolve();
}

function worldMethods(state: FakeState): World {
  return {
    wrangler: async (args, more) => await fakeWrangler(state, args, more),
    ask: async (address, request) => await fakeAsk(state, address, request),
    leads_somewhere: async (host) => {
      const use = state.taken.has(host) ? 'taken' : 'free';
      return await Promise.resolve(state.hears_no_names ? 'unknown' : use);
    },
    download: async (address) => await fakeDownload(state, address),
    knows_hybrid: () => state.knows_hybrid,
    key_exchange: async (address) =>
      await Promise.resolve(URL.canParse(address) ? state.key_exchange : 'unknown'),
    read: (path) => fakeRead(state, path),
    write: (path, bytes) => {
      fakeWrite(state, path, bytes);
    },
    read_folder: (path) => fakeReadFolder(state, path),
    write_folder: (path, files) => {
      fakeWriteFolder(state, path, files);
    },
    unpacked: async <T>(files: Files, work: (folder: string) => Promise<T>) => {
      return await fakeUnpacked(state, files, work);
    },
    random: (bytes) => fakeRandom(state, bytes),
    now: () => fakeNow(state),
    wait: async (ms) => {
      await fakeWait(state, ms);
    },
    say: (line) => {
      state.lines.push(line);
      state.events.push({ kind: 'say', line });
    },
    read_line: async () => Promise.resolve(state.typed.shift() ?? ''),
  };
}

function defaultHosted(name: string): Hosted {
  return {
    address: deployedTarget(name),
    domain: null,
    bucket: `${name}-files`,
    previous: null,
  };
}

function initialDb(state: FakeState, release: string): { steps: number; oldest: number } {
  const info = state.releases.get(release) ?? {};
  if (info.fail_migration !== undefined) {
    return { steps: 0, oldest: 0 };
  }
  const known = info.schema_version ?? 1;
  const readable = info.readable_from ?? known;
  return { steps: known, oldest: Math.min(known, readable) };
}

function addForeignWorker(state: FakeState, name: string): void {
  const worker = newWorker(name);
  worker.openmind = false;
  const id = `v${state.next_version}`;
  state.next_version += 1;
  const version: FakeVersion = {
    id,
    release: '',
    hosted: { address: '', domain: null, bucket: '', previous: null },
    openmind: false,
    bindings: [{ type: 'kv_namespace', name: 'OTHER', text: null }],
    secrets: new Map(),
    migration_tag: 'v1',
  };
  worker.versions.set(id, version);
  worker.current_id = id;
  state.workers.set(name, worker);
}

function applyBackupSetup(backup: BackupState, setup: BackupSetup): void {
  if (setup.mode !== undefined) {
    backup.mode = setup.mode;
  }
  if (setup.newest_good_at !== undefined) {
    backup.newest_good_at = setup.newest_good_at;
  }
  if (setup.is_failing !== undefined) {
    backup.is_failing = setup.is_failing;
  }
  backup.failed_tries = setup.failed_tries ?? backup.failed_tries;
}

function addInstance(state: FakeState, name: string, setup: InstanceSetup): string {
  const hosted = setup.hosted ?? defaultHosted(name);
  const worker = newWorker(name);
  worker.is_set_up = setup.is_set_up ?? false;
  worker.sends_email = setup.sends_email ?? false;
  worker.moving = setup.moving ?? null;
  worker.db = initialDb(state, setup.release);
  if (setup.backup !== undefined) {
    applyBackupSetup(worker.backup, setup.backup);
  }
  state.buckets.add(hosted.bucket);
  if (hosted.address !== '') {
    worker.addresses.add(httpBase(hosted.address));
  }
  state.workers.set(name, worker);
  return addVersion(state, worker, {
    id: '',
    release: setup.release,
    hosted,
    openmind: true,
    bindings: openmindBindings(setup.release, hosted),
    secrets: new Map(Object.entries(setup.secrets ?? {})),
    migration_tag: 'v1',
  });
}

function workerNamed(state: FakeState, name: string): FakeWorker | null {
  return state.workers.get(name) ?? null;
}

function setBackup(state: FakeState, name: string, setup: BackupSetup): void {
  const worker = workerNamed(state, name);
  if (worker !== null) {
    applyBackupSetup(worker.backup, setup);
  }
}

function currentOf(
  state: FakeState,
  name: string,
): { readonly release: string; readonly hosted: Hosted; readonly version_id: string } | null {
  const worker = workerNamed(state, name);
  if (worker === null || worker.current_id === null) {
    return null;
  }
  const version = worker.versions.get(worker.current_id);
  if (version === undefined) {
    return null;
  }
  return { release: version.release, hosted: version.hosted, version_id: version.id };
}

function secretsOf(state: FakeState, name: string): ReadonlyMap<string, string> {
  const worker = workerNamed(state, name);
  return (worker === null ? undefined : versionNow(worker)?.secrets) ?? new Map<string, string>();
}

type FaultMethods = 'loseAddress' | 'breakCommand' | 'breakAfterDeploy' | 'objects';

function faultMethods(state: FakeState): Pick<FakeCloudflare, FaultMethods> {
  return {
    loseAddress: (name) => {
      workerNamed(state, name)?.addresses.clear();
    },
    breakCommand: (start, says) => {
      if (says === null) {
        state.broken.delete(start);
      } else {
        state.broken.set(start, says);
      }
    },
    breakAfterDeploy: (says) => {
      state.half_deploys = says;
    },
    objects: () => [...state.objects.keys()],
  };
}

type SetupKey =
  | 'cutOffAfter'
  | 'externalCalls'
  | 'setSignedIn'
  | 'registerRelease'
  | 'addForeignWorker'
  | 'addInstance'
  | 'setFile'
  | 'setFolder'
  | 'folder';

function setupMethods(state: FakeState): Pick<FakeCloudflare, SetupKey> {
  return {
    cutOffAfter: (calls) => {
      state.cutoff = calls;
      state.external = 0;
    },
    externalCalls: () => state.external,
    setSignedIn: (value) => {
      state.signed_in = value;
    },
    registerRelease: (version, info) => {
      state.releases.set(version, info);
    },
    addForeignWorker: (name) => {
      addForeignWorker(state, name);
    },
    addInstance: (name, setup) => addInstance(state, name, setup),
    setFile: (path, content) => {
      const bytes = typeof content === 'string' ? new TextEncoder().encode(content) : content;
      state.files.set(path, bytes);
    },
    setFolder: (path, files) => {
      state.trees.set(path, new Map(files));
    },
    folder: (path) => state.trees.get(path) ?? new Map(),
  };
}

function helperMethods(
  state: FakeState,
): Omit<
  FakeCloudflare,
  | keyof World
  | FaultMethods
  | MoveMethodKey
  | SetupKey
  | 'lines'
  | 'events'
  | 'wranglerCalls'
  | 'askCalls'
  | 'type'
> {
  return {
    setHttp: (address, response) => {
      state.http.set(address, response);
    },
    setDownload: (address, bytes) => {
      state.downloads.set(address, bytes);
    },
    setReach: (reach) => {
      state.reach = reach;
    },
    forgetHybrid: () => {
      state.knows_hybrid = false;
    },
    setKeyExchange: (seen) => {
      state.key_exchange = seen;
    },
    setBackup: (name, setup) => {
      setBackup(state, name, setup);
    },
    silenceRelease: (version) => {
      state.silent.add(version);
    },
    setLiveVersions: (name, versions) => {
      const worker = workerNamed(state, name);
      if (worker !== null) {
        worker.live = versions;
      }
    },
    buckets: () => [...state.buckets].sort(),
    secretNames: (name) => [...secretsOf(state, name).keys()].sort(),
    secretValue: (name, key) => secretsOf(state, name).get(key),
    current: (name) => currentOf(state, name),
    versionIds: (name) => [...(workerNamed(state, name)?.versions.keys() ?? [])],
    isForeign: (name) => {
      const worker = workerNamed(state, name);
      return worker !== null && !worker.openmind;
    },
    regions: () => state.regions,
    deployCount: () => state.wranglerCalls.filter((call) => call.args[0] === 'deploy').length,
  };
}

type MoveMethodKey =
  | 'rootKeyName'
  | 'setOldMove'
  | 'setOldMoved'
  | 'silenceNextMove'
  | 'setRehearsalFault'
  | 'setGoingFault'
  | 'setMoveReport'
  | 'setMoveEmailCode'
  | 'moveCode'
  | 'moveState'
  | 'setMoveState'
  | 'moveBeginCount'
  | 'moveTakeCount'
  | 'isSetUp'
  | 'advance'
  | 'clearTyped';

function moveMethods(state: FakeState): Pick<FakeCloudflare, MoveMethodKey> {
  return {
    rootKeyName: (root) => keyNameOf(root),
    setOldMove: (setup) => {
      state.move.setOldMove(setup);
    },
    setOldMoved: (value) => {
      state.move.setOldMoved(value);
    },
    silenceNextMove: (what) => {
      state.move.silenceNext(what);
    },
    setRehearsalFault: (fault) => {
      state.move.setRehearsalFault(fault);
    },
    setGoingFault: (fault) => {
      state.move.setGoingFault(fault);
    },
    setMoveReport: (setup) => {
      state.move.setMoveReport(setup);
    },
    setMoveEmailCode: (code) => {
      state.move.setMoveEmailCode(code);
    },
    moveCode: (name) => state.move.moveCode(name),
    moveState: (name) => state.move.moveState(name),
    setMoveState: (name, moveState) => {
      state.move.setMoveState(name, moveState);
    },
    moveBeginCount: () => state.move.moveBeginCount(),
    moveTakeCount: () => state.move.moveTakeCount(),
    isSetUp: (name) => workerNamed(state, name)?.is_set_up ?? false,
    advance: (ms) => {
      state.clock += ms;
    },
    clearTyped: () => {
      state.typed.length = 0;
    },
  };
}

function typingMethods(state: FakeState): Pick<FakeCloudflare, 'type'> {
  return {
    type: (...lines) => {
      state.typed.push(...lines);
    },
  };
}

function optionAccounts(options: FakeOptions | undefined): readonly FakeAccount[] {
  const given = options?.accounts;
  if (given === undefined) {
    return [{ id: 'acct-one', name: 'Harbour Yoga' }];
  }
  return [...given];
}

interface FlagOptions {
  readonly signed_in: boolean;
  readonly login_succeeds: boolean;
  readonly r2_on: boolean;
  readonly buckets: readonly string[];
}

function optionFlags(options: FakeOptions | undefined): FlagOptions {
  const source = options ?? {};
  const signed = source.signed_in;
  const login = source.login_succeeds;
  const r2 = source.r2_on;
  const buckets = source.buckets;
  return {
    signed_in: signed !== false,
    login_succeeds: login !== false,
    r2_on: r2 !== false,
    buckets: buckets === undefined ? [] : [...buckets],
  };
}

/** Makes a fresh made-up Cloudflare behind the one World interface. */
export function createFakeWorld(options?: FakeOptions): FakeCloudflare {
  const flags = optionFlags(options);
  const state: FakeState = {
    accounts: [...optionAccounts(options)],
    signed_in: flags.signed_in,
    login_succeeds: flags.login_succeeds,
    r2_on: flags.r2_on,
    reach: 'nobody',
    knows_hybrid: true,
    key_exchange: 'post-quantum',
    buckets: new Set(flags.buckets),
    objects: new Map(),
    object_times: new Map(),
    broken: new Map(),
    half_deploys: null,
    workers: new Map(),
    move: createMoveFake(),
    releases: new Map(),
    files: new Map(),
    http: new Map(),
    downloads: new Map(),
    silent: new Set(),
    folders: new Map(),
    trees: new Map(),
    next_folder: 1,
    next_version: 1,
    next_backup: 1,
    clock: START_CLOCK,
    cutoff: null,
    external: 0,
    rand: 0x1234abcd,
    lines: [],
    events: [],
    wranglerCalls: [],
    askCalls: [],
    typed: [...(options?.typed ?? [])],
    taken: new Set(options?.taken),
    regions: [],
    hears_no_names: options?.hears_no_names ?? false,
  };
  return {
    ...worldMethods(state),
    ...setupMethods(state),
    ...helperMethods(state),
    ...moveMethods(state),
    ...faultMethods(state),
    ...typingMethods(state),
    lines: state.lines,
    events: state.events,
    wranglerCalls: state.wranglerCalls,
    askCalls: state.askCalls,
  };
}
