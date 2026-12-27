import { putSecrets } from './cloudflare.ts';
import { isFields, parseJson, type Fields, type Json } from './json.ts';
import { httpBase } from './settings.ts';
import { Stopped } from './stopped.ts';
import type { World } from './world.ts';

const STATE_PATH = '/api/upkeep/state';
const BACKUP_PATH = '/api/upkeep/backup';
const POLL_MS = 2_000;
const DOOR_WAIT_MS = 120_000;
const BACKUP_WAIT_MS = 900_000;
const UPKEEP_KEY_BYTES = 32;

/** How the instance's backups stand. */
export interface BackupFacts {
  readonly newest_good_at: string | null;
  readonly newest_good_id: string | null;
  readonly is_failing: boolean;
  readonly is_running: boolean;
}

/** What the upkeep door says about the instance. */
export interface InstanceState {
  readonly release: string | null;
  readonly database: 'ready' | 'refused';
  readonly fault: string | null;
  readonly steps_here: number | null;
  readonly steps_known: number;
  readonly is_set_up: boolean;
  readonly has_root_key: boolean;
  readonly has_set_up_code: boolean;
  readonly has_bucket: boolean;
  readonly sends_email: boolean;
  readonly backup: BackupFacts | null;
}

/** A backup that finished after it was asked for. */
export interface BackupDone {
  readonly asked_at: string;
  readonly made_at: string;
}

/** Where one instance is: the Worker's name, its account and its address. */
export interface DoorOptions {
  readonly name: string;
  readonly account: string;
  readonly address: string;
}

/** What work may do through the door while the short-lived key is set. */
export interface Door {
  state(): Promise<InstanceState>;
  tryState(): Promise<InstanceState | null>;
  backup(): Promise<BackupDone>;
}

interface DoorCall {
  readonly world: World;
  readonly base: string;
  readonly key: string;
}

interface BackupProgress {
  readonly askedAt: string;
  readonly sawRunning: boolean;
}

interface BackupStep {
  readonly done: BackupDone | null;
  readonly askedAt: string;
  readonly sawRunning: boolean;
}

function backupFactsOf(value: Json): BackupFacts | null {
  if (!isFields(value)) {
    return null;
  }
  const newestAt = value['newest_good_at'];
  const newestId = value['newest_good_id'];
  const failing = value['is_failing'];
  const running = value['is_running'];
  if (newestAt !== null && typeof newestAt !== 'string') {
    return null;
  }
  if (newestId !== null && typeof newestId !== 'string') {
    return null;
  }
  if (typeof failing !== 'boolean' || typeof running !== 'boolean') {
    return null;
  }
  return {
    newest_good_at: newestAt,
    newest_good_id: newestId,
    is_failing: failing,
    is_running: running,
  };
}

function nullableString(fields: Fields, key: string): string | null | undefined {
  const value = fields[key];
  if (value === null || typeof value === 'string') {
    return value;
  }
  return undefined;
}

function nullableNumber(fields: Fields, key: string): number | null | undefined {
  const value = fields[key];
  if (value === null || typeof value === 'number') {
    return value;
  }
  return undefined;
}

function booleanField(fields: Fields, key: string): boolean | undefined {
  const value = fields[key];
  return typeof value === 'boolean' ? value : undefined;
}

interface StateCore {
  readonly release: string | null;
  readonly database: 'ready' | 'refused';
  readonly fault: string | null;
  readonly steps_here: number | null;
  readonly steps_known: number;
}

interface StateFlags {
  readonly is_set_up: boolean;
  readonly has_root_key: boolean;
  readonly has_set_up_code: boolean;
  readonly has_bucket: boolean;
  readonly sends_email: boolean;
}

function coreOf(fields: Fields): StateCore | null {
  const release = nullableString(fields, 'release');
  if (release === undefined) {
    return null;
  }
  const database = fields['database'];
  if (database !== 'ready' && database !== 'refused') {
    return null;
  }
  const fault = nullableString(fields, 'fault');
  if (fault === undefined) {
    return null;
  }
  const stepsHere = nullableNumber(fields, 'steps_here');
  if (stepsHere === undefined) {
    return null;
  }
  const stepsKnown = fields['steps_known'];
  if (typeof stepsKnown !== 'number') {
    return null;
  }
  return { release, database, fault, steps_here: stepsHere, steps_known: stepsKnown };
}

function flagsOf(fields: Fields): StateFlags | null {
  const isSetUp = booleanField(fields, 'is_set_up');
  const hasRoot = booleanField(fields, 'has_root_key');
  const hasCode = booleanField(fields, 'has_set_up_code');
  const hasBucket = booleanField(fields, 'has_bucket');
  const sendsEmail = booleanField(fields, 'sends_email');
  if (
    isSetUp === undefined ||
    hasRoot === undefined ||
    hasCode === undefined ||
    hasBucket === undefined ||
    sendsEmail === undefined
  ) {
    return null;
  }
  return {
    is_set_up: isSetUp,
    has_root_key: hasRoot,
    has_set_up_code: hasCode,
    has_bucket: hasBucket,
    sends_email: sendsEmail,
  };
}

function backupOf(fields: Fields): BackupFacts | null | undefined {
  const value = fields['backup'];
  if (value === undefined) {
    return undefined;
  }
  if (value === null) {
    return null;
  }
  return backupFactsOf(value) ?? undefined;
}

function instanceStateOf(fields: Fields): InstanceState | null {
  const core = coreOf(fields);
  const flags = flagsOf(fields);
  const backup = backupOf(fields);
  if (core === null || flags === null || backup === undefined) {
    return null;
  }
  return { ...core, ...flags, backup };
}

function stateOf(body: string): InstanceState | null {
  const parsed = parseJson(body);
  return isFields(parsed) ? instanceStateOf(parsed) : null;
}

function requestFor(method: 'GET' | 'POST', key: string): { method: 'GET' | 'POST'; key: string } {
  return { method, key };
}

async function askState(call: DoorCall): Promise<InstanceState | null> {
  const answer = await call.world.ask(`${call.base}${STATE_PATH}`, requestFor('GET', call.key));
  if (answer?.status !== 200) {
    return null;
  }
  return stateOf(answer.body);
}

async function poll<T>(
  world: World,
  options: {
    readonly deadline: number;
    readonly most: number;
    readonly check: () => Promise<T | null>;
  },
): Promise<T | null> {
  for (let attempt = 0; attempt < options.most; attempt += 1) {
    if (attempt > 0 && world.now() >= options.deadline) {
      return null;
    }
    const found = await options.check();
    if (found !== null) {
      return found;
    }
    if (attempt + 1 < options.most) {
      await world.wait(POLL_MS);
    }
  }
  return null;
}

function mostAttempts(waitMs: number): number {
  return Math.floor(waitMs / POLL_MS) + 1;
}

async function waitForDoor(call: DoorCall): Promise<void> {
  const deadline = call.world.now() + DOOR_WAIT_MS;
  const found = await poll(call.world, {
    deadline,
    most: mostAttempts(DOOR_WAIT_MS),
    check: async () => await askState(call),
  });
  if (found === null) {
    throw new Stopped(
      'The instance did not answer after it was deployed. Wait a minute and run the command again.',
    );
  }
}

function askedAtOf(body: string): string | null {
  const parsed = parseJson(body);
  if (!isFields(parsed) || typeof parsed['asked_at'] !== 'string') {
    return null;
  }
  return parsed['asked_at'];
}

function problemCode(body: string): string | null {
  const parsed = parseJson(body);
  if (!isFields(parsed) || typeof parsed['code'] !== 'string') {
    return null;
  }
  return parsed['code'];
}

function refusalMessage(status: number, body: string): string {
  const code = problemCode(body);
  if (code === 'not_set_up') {
    return 'This instance is not set up yet, so there is nothing to back up. Finish the set-up first.';
  }
  if (code === 'unavailable') {
    return 'This instance could not make a backup because its database is not ready. Fix the database, then try again.';
  }
  return `The instance refused to make a backup (it answered with status ${status}). Run doctor, then try again.`;
}

async function requestBackup(call: DoorCall): Promise<string> {
  const answer = await call.world.ask(`${call.base}${BACKUP_PATH}`, requestFor('POST', call.key));
  if (answer === null) {
    throw new Stopped(
      'The instance did not answer when asked to make a backup. Wait a minute and try again.',
    );
  }
  if (answer.status !== 202) {
    throw new Stopped(refusalMessage(answer.status, answer.body));
  }
  const askedAt = askedAtOf(answer.body);
  if (askedAt === null) {
    throw new Stopped(
      'The instance accepted the backup but did not say when it was asked. Run doctor, then try again.',
    );
  }
  return askedAt;
}

function newerGood(newest: string | null, askedAt: string): string | null {
  if (newest === null) {
    return null;
  }
  const made = Date.parse(newest);
  const asked = Date.parse(askedAt);
  if (Number.isNaN(made) || Number.isNaN(asked)) {
    return null;
  }
  return made >= asked ? newest : null;
}

async function readBackup(
  call: DoorCall,
  state: InstanceState | null,
  progress: BackupProgress,
): Promise<BackupStep> {
  const same: BackupStep = {
    done: null,
    askedAt: progress.askedAt,
    sawRunning: progress.sawRunning,
  };
  if (state === null || state.backup === null) {
    return same;
  }
  const facts = state.backup;
  const good = newerGood(facts.newest_good_at, progress.askedAt);
  if (good !== null) {
    return {
      done: { asked_at: progress.askedAt, made_at: good },
      askedAt: progress.askedAt,
      sawRunning: progress.sawRunning,
    };
  }
  if (facts.is_failing) {
    throw new Stopped(
      'The backup failed. Open Settings in your Openmind to see what happened, then run the command again.',
    );
  }
  if (facts.is_running) {
    return { done: null, askedAt: progress.askedAt, sawRunning: true };
  }
  if (progress.sawRunning) {
    const askedAt = await requestBackup(call);
    return { done: null, askedAt, sawRunning: false };
  }
  return same;
}

async function waitForBackup(call: DoorCall, firstAsked: string): Promise<BackupDone> {
  const deadline = call.world.now() + BACKUP_WAIT_MS;
  let progress: BackupProgress = { askedAt: firstAsked, sawRunning: false };
  for (let attempt = 0; attempt < mostAttempts(BACKUP_WAIT_MS); attempt += 1) {
    if (attempt > 0 && call.world.now() >= deadline) {
      break;
    }
    const state = await askState(call);
    const step = await readBackup(call, state, progress);
    if (step.done !== null) {
      return step.done;
    }
    progress = { askedAt: step.askedAt, sawRunning: step.sawRunning };
    if (attempt + 1 < mostAttempts(BACKUP_WAIT_MS)) {
      await call.world.wait(POLL_MS);
    }
  }
  throw new Stopped(
    'The backup did not finish within 15 minutes. Open Settings in your Openmind to see what happened, then run the command again.',
  );
}

async function makeBackup(call: DoorCall): Promise<BackupDone> {
  const askedAt = await requestBackup(call);
  return await waitForBackup(call, askedAt);
}

function doorFor(call: DoorCall): Door {
  return {
    state: async () => {
      const state = await askState(call);
      if (state === null) {
        throw new Stopped('The instance did not answer. Wait a minute and run the command again.');
      }
      return state;
    },
    tryState: async () => await askState(call),
    backup: async () => await makeBackup(call),
  };
}

/** Sets a fresh UPKEEP_KEY, waits until the instance answers, runs work, and removes the key. */
export async function withDoor<T>(
  world: World,
  options: DoorOptions,
  work: (door: Door) => Promise<T>,
): Promise<T> {
  const key = Buffer.from(world.random(UPKEEP_KEY_BYTES)).toString('base64url');
  const ref = { name: options.name, account: options.account };
  const call: DoorCall = { world, base: httpBase(options.address), key };
  await putSecrets(world, ref, { UPKEEP_KEY: key });
  try {
    await waitForDoor(call);
    return await work(doorFor(call));
  } finally {
    await putSecrets(world, ref, { UPKEEP_KEY: null });
  }
}
