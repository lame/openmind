import { createHash } from 'node:crypto';
import { putObject, removeObject, type WorkerRef } from './cloudflare.ts';
import { isFields, parseJson, type Fields, type Json } from './json.ts';
import { ledgerOf, ledgerToOf, type LedgerFacts, type LedgerTo } from './ledger-state.ts';
import { moveDoor, type MoveDoor } from './move-door.ts';
import { heldOf, restoreDoor, type HeldKind, type RestoreDoor } from './restore-door.ts';
import { httpBase } from './settings.ts';
import { Stopped } from './stopped.ts';
import { wayBackOf, type WayBack } from './way-back.ts';
import type { AskAnswer, AskRequest, World } from './world.ts';

const STATE_PATH = '/api/upkeep/state';
const BACKUP_PATH = '/api/upkeep/backup';
/** Where the instance looks for an object named by the hash of the key. Each visit has its own. */
const KEY_FOLDER = 'upkeep/door/';
const POLL_MS = 2_000;
const BACKUP_WAIT_MS = 900_000;
/** A backup that runs when another is asked for can swallow the wish, so it is asked for again. */
const ASK_AGAIN_MS = 30_000;
const KEY_BYTES = 32;
/** A key stops working after an hour, so it is replaced before that while a command runs long. */
const KEY_REFRESH_MS = 40 * 60 * 1000;

/** How the instance's backups stand. */
export interface BackupFacts {
  readonly newest_good_at: string | null;
  readonly newest_good_id: string | null;
  readonly is_failing: boolean;
  readonly is_running: boolean;
  /** Tries in a row that failed, without one that runs now. */
  readonly failed_tries: number;
}

/** Where a move stands, for whoever looks after the instance. */
export interface Moving {
  readonly side: 'old' | 'new';
  readonly state: string;
  readonly other: string | null;
  readonly may_be_deleted: boolean;
}

/** What the upkeep door says about the instance. */
export interface InstanceState {
  readonly release: string | null;
  readonly database: 'ready' | 'refused';
  readonly fault: string | null;
  readonly steps_here: number | null;
  readonly steps_known: number;
  /** Null when the database was refused, because then nobody can tell. */
  readonly is_set_up: boolean | null;
  readonly has_root_key: boolean;
  /** The name of its root key. A release that does not send it counts as null. */
  readonly root_key: string | null;
  readonly has_set_up_code: boolean;
  readonly has_bucket: boolean;
  readonly sends_email: boolean;
  readonly backup: BackupFacts | null;
  /** What waits for a person since a restore. Releases from before that say nothing of it. */
  readonly held: readonly HeldKind[] | null;
  /** Where a move stands, if there is one. Releases from before that say nothing of it. */
  readonly moving: Moving | null;
  /** Kept before a release last changed the database. Releases from before that say nothing of it. */
  readonly way_back: WayBack | null;
  /** The copy of every change with another company. Releases from before that say nothing of it. */
  readonly ledger: LedgerFacts | null;
  readonly ledger_to: LedgerTo | null;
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
  readonly bucket: string;
}

/** What was heard while waiting for a state. */
export interface Waited {
  readonly state: InstanceState | null;
  readonly is_wanted: boolean;
}

/** What work may do through the door while the short-lived key is there. */
export interface Door extends RestoreDoor, MoveDoor {
  wait(ms: number, isWanted: (state: InstanceState) => boolean): Promise<Waited>;
  backup(before: BackupFacts | null): Promise<BackupDone>;
}

export interface DoorCall {
  readonly world: World;
  readonly base: string;
  ask(path: string, request: Omit<AskRequest, 'key'>): Promise<AskAnswer | null>;
}

function backupFactsOf(value: Json): BackupFacts | null {
  if (!isFields(value)) {
    return null;
  }
  const newestAt = nullableString(value, 'newest_good_at');
  const newestId = nullableString(value, 'newest_good_id');
  const failing = value['is_failing'];
  const running = value['is_running'];
  if (newestAt === undefined || newestId === undefined) {
    return null;
  }
  const tries = value['failed_tries'];
  if (typeof failing !== 'boolean' || typeof running !== 'boolean' || typeof tries !== 'number') {
    return null;
  }
  return {
    newest_good_at: newestAt,
    newest_good_id: newestId,
    is_failing: failing,
    is_running: running,
    failed_tries: tries,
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
  /** Null when the database was refused, because then nobody can tell. */
  readonly is_set_up: boolean | null;
  readonly has_root_key: boolean;
  readonly root_key: string | null;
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
  const isSetUp = fields['is_set_up'] === null ? null : booleanField(fields, 'is_set_up');
  const hasRoot = booleanField(fields, 'has_root_key');
  const rootKey = fields['root_key'] === undefined ? null : nullableString(fields, 'root_key');
  const hasCode = booleanField(fields, 'has_set_up_code');
  const hasBucket = booleanField(fields, 'has_bucket');
  const sendsEmail = booleanField(fields, 'sends_email');
  if (
    isSetUp === undefined ||
    hasRoot === undefined ||
    rootKey === undefined ||
    hasCode === undefined ||
    hasBucket === undefined ||
    sendsEmail === undefined
  ) {
    return null;
  }
  return {
    is_set_up: isSetUp,
    has_root_key: hasRoot,
    root_key: rootKey,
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

function movingOf(value: Json | undefined): Moving | null | undefined {
  if (value === undefined || value === null) {
    return null;
  }
  if (!isFields(value)) {
    return undefined;
  }
  const side = value['side'];
  const state = value['state'];
  const other = nullableString(value, 'other');
  const mayBeDeleted = booleanField(value, 'may_be_deleted');
  if (
    (side !== 'old' && side !== 'new') ||
    typeof state !== 'string' ||
    other === undefined ||
    mayBeDeleted === undefined
  ) {
    return undefined;
  }
  return { side, state, other, may_be_deleted: mayBeDeleted };
}

function instanceStateOf(fields: Fields): InstanceState | null {
  const core = coreOf(fields);
  const flags = flagsOf(fields);
  const backup = backupOf(fields);
  const moving = movingOf(fields['moving']);
  if (core === null || flags === null || backup === undefined || moving === undefined) {
    return null;
  }
  const way_back = wayBackOf(fields['way_back']);
  const ledger = ledgerOf(fields['ledger']);
  const ledger_to = ledgerToOf(fields['ledger_to']);
  const held = heldOf(fields['held']);
  return { ...core, ...flags, backup, held, moving, way_back, ledger, ledger_to };
}

function stateOf(body: string): InstanceState | null {
  const parsed = parseJson(body);
  return isFields(parsed) ? instanceStateOf(parsed) : null;
}

async function askState(call: DoorCall): Promise<InstanceState | null> {
  const answer = await call.ask(STATE_PATH, { method: 'GET' });
  if (answer?.status !== 200) {
    return null;
  }
  return stateOf(answer.body);
}

/** Asks for the state until it is as wanted, or the time is over. Answers the last one heard. */
async function waitForState(
  call: DoorCall,
  waitMs: number,
  isWanted: (state: InstanceState) => boolean,
): Promise<Waited> {
  const deadline = call.world.now() + waitMs;
  let last: InstanceState | null = null;
  for (;;) {
    const state = await askState(call);
    if (state !== null && isWanted(state)) {
      return { state, is_wanted: true };
    }
    last = state ?? last;
    if (call.world.now() + POLL_MS > deadline) {
      return { state: last, is_wanted: false };
    }
    await call.world.wait(POLL_MS);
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
  const answer = await call.ask(BACKUP_PATH, { method: 'POST' });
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

async function waitForBackup(call: DoorCall, failedBefore: number): Promise<BackupDone> {
  const deadline = call.world.now() + BACKUP_WAIT_MS;
  // One that began after the first wish holds all that was there then.
  const askedAt = await requestBackup(call);
  let askedLast = call.world.now();
  while (call.world.now() < deadline) {
    await call.world.wait(POLL_MS);
    const facts = (await askState(call))?.backup ?? null;
    if (facts === null) {
      continue;
    }
    const good = newerGood(facts.newest_good_at, askedAt);
    if (good !== null) {
      return { asked_at: askedAt, made_at: good };
    }
    if (facts.failed_tries > failedBefore) {
      throw new Stopped(
        'The backup failed. Nothing was changed. Run npx openmind-host doctor to see what is wrong, then run the command again.',
      );
    }
    if (!facts.is_running && call.world.now() - askedLast >= ASK_AGAIN_MS) {
      await requestBackup(call);
      askedLast = call.world.now();
    }
  }
  throw new Stopped(
    'The backup did not finish within 15 minutes. Run npx openmind-host doctor to see how it stands, then run the command again.',
  );
}

function hashOf(key: string): string {
  return createHash('sha256').update(key).digest('base64url');
}

function keyPath(bucket: string, key: string): string {
  return `${bucket}/${KEY_FOLDER}${hashOf(key)}`;
}

/** The key ends by itself after an hour, so a key that stays behind only needs a word. */
async function shut(world: World, ref: WorkerRef, bucket: string, key: string): Promise<void> {
  try {
    await removeObject(world, ref, keyPath(bucket, key));
  } catch (error) {
    if (!(error instanceof Stopped)) {
      throw error;
    }
    world.say(
      `The key of this visit could not be removed from the bucket ${bucket}. It stops working by itself within an hour.`,
    );
  }
}

async function dropKey(world: World, ref: WorkerRef, bucket: string, key: string): Promise<void> {
  try {
    await removeObject(world, ref, keyPath(bucket, key));
  } catch {
    return;
  }
}

/**
 * Puts the hash of a fresh key into the instance's bucket, runs work, and removes it. Only who may
 * change the Cloudflare account can do that.
 *
 * It is no secret of the Worker, because each change of a secret makes a new version of the Worker,
 * and Cloudflare allows none after an older version was put back.
 */
export async function withDoor<T>(
  world: World,
  options: DoorOptions,
  work: (door: Door) => Promise<T>,
): Promise<T> {
  const ref = { name: options.name, account: options.account };
  const bucket = options.bucket;
  let key = Buffer.from(world.random(KEY_BYTES)).toString('base64url');
  await putObject(world, ref, keyPath(bucket, key), 'open');
  let putAt = world.now();
  const keepFresh = async (): Promise<string> => {
    if (world.now() - putAt > KEY_REFRESH_MS) {
      const fresh = Buffer.from(world.random(KEY_BYTES)).toString('base64url');
      try {
        await putObject(world, ref, keyPath(bucket, fresh), 'open');
      } catch (error) {
        if (!(error instanceof Stopped)) {
          throw error;
        }
        return key;
      }
      const old = key;
      key = fresh;
      putAt = world.now();
      await dropKey(world, ref, bucket, old);
    }
    return key;
  };
  const base = httpBase(options.address);
  const call: DoorCall = {
    world,
    base,
    ask: async (path, request) => {
      const using = await keepFresh();
      return await world.ask(`${base}${path}`, { ...request, key: using });
    },
  };
  try {
    return await work({
      wait: async (ms, isWanted) => await waitForState(call, ms, isWanted),
      ...restoreDoor(call),
      ...moveDoor(call),
      backup: async (before) => await waitForBackup(call, before?.failed_tries ?? 0),
    });
  } finally {
    await shut(world, ref, bucket, key);
  }
}
