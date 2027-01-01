import {
  bucketReach,
  bucketState,
  currentWorker,
  listSecrets,
  resolveAccount,
  R2_OFF_MESSAGE,
  type WorkerNow,
  type WorkerRef,
} from '../cloudflare.ts';
import { withDoor, type InstanceState } from '../door.ts';
import { ledgerWords } from '../ledger-state.ts';
import { compareVersions } from '../manifest.ts';
import { newestRelease } from '../release-source.ts';
import { httpBase, setUpAddress, type Hosted } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import { wayBackWords } from '../way-back.ts';
import type { World } from '../world.ts';
import { stateNow, workerRef } from './common.ts';

const BACKUP_LIMIT_MS = 36 * 60 * 60 * 1000;
const REQUIRED_SECRETS: readonly string[] = ['ROOT_SECRET', 'SETUP_CODE'];

/** Options of doctor. */
export interface DoctorOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly trust: readonly string[];
}

type Status = 'ok' | 'look' | 'wrong';

interface Check {
  readonly status: Status;
  readonly text: string;
}

interface Probe {
  readonly state: InstanceState | null;
  readonly address: string | null;
  readonly why: string | null;
  readonly error: string | null;
}

function good(text: string): Check {
  return { status: 'ok', text };
}

function look(text: string): Check {
  return { status: 'look', text };
}

function wrong(text: string): Check {
  return { status: 'wrong', text };
}

function report(world: World, check: Check): boolean {
  world.say(`${check.status}: ${check.text}`);
  return check.status === 'wrong';
}

function workerGap(now: WorkerNow | null): string {
  if (now === null) {
    return 'the Worker could not be checked';
  }
  return now.kind === 'none' ? 'the Worker is not there' : 'the Worker is not an Openmind';
}

function knownAddress(hosted: Hosted): string | null {
  if (hosted.address !== '') {
    return hosted.address;
  }
  return hosted.domain;
}

async function signInCheck(
  world: World,
  wanted: string | undefined,
): Promise<{ readonly check: Check; readonly account: string | null }> {
  try {
    const account = await resolveAccount(world, wanted);
    return { check: good('You are signed in to Cloudflare.'), account };
  } catch (error) {
    if (error instanceof Stopped) {
      return { check: wrong(error.message), account: null };
    }
    throw error;
  }
}

function workerText(now: WorkerNow, name: string): Check {
  if (now.kind === 'openmind') {
    return good(
      `The Worker ${name} is there and runs release ${now.release ?? 'an unknown release'}.`,
    );
  }
  if (now.kind === 'foreign') {
    return wrong(
      `A Worker named ${name} already exists, and it is not an Openmind. Choose another name with --name <worker>.`,
    );
  }
  return wrong(
    `There is no Worker named ${name} in this Cloudflare account. Run npx openmind-host create first.`,
  );
}

async function workerCheck(
  world: World,
  ref: WorkerRef,
): Promise<{ readonly check: Check; readonly now: WorkerNow | null }> {
  try {
    const now = await currentWorker(world, ref);
    return { check: workerText(now, ref.name), now };
  } catch (error) {
    if (error instanceof Stopped) {
      return { check: wrong(error.message), now: null };
    }
    throw error;
  }
}

function missingSecrets(names: readonly string[]): readonly string[] {
  return REQUIRED_SECRETS.filter((name) => !names.includes(name));
}

async function secretsCheck(world: World, ref: WorkerRef, now: WorkerNow | null): Promise<Check> {
  if (now?.kind !== 'openmind') {
    return look(`The secrets were not checked because ${workerGap(now)}.`);
  }
  try {
    const missing = missingSecrets(await listSecrets(world, ref));
    if (missing.length === 0) {
      return good('Both ROOT_SECRET and SETUP_CODE are set.');
    }
    return wrong(
      `These secrets are missing: ${missing.join(', ')}. Run npx openmind-host create to finish the missing ones, or put ROOT_SECRET back from your recovery sheet if the instance has data.`,
    );
  } catch (error) {
    if (error instanceof Stopped) {
      return wrong(error.message);
    }
    throw error;
  }
}

async function reachCheck(world: World, ref: WorkerRef, bucket: string): Promise<Check> {
  const reach = await bucketReach(world, ref, bucket);
  if (reach === 'private') {
    return good(`The bucket ${bucket} is there, and it has no public address.`);
  }
  if (reach === 'public') {
    return wrong(
      `The bucket ${bucket} has a public address, so anyone who has the name of a file can read it. Open the bucket in the Cloudflare dashboard, then Settings, and take away its public address and its domains.`,
    );
  }
  return look(
    `The bucket ${bucket} is there. Whether it has a public address could not be checked. Look in the Cloudflare dashboard: open the bucket, then Settings.`,
  );
}

async function bucketCheck(world: World, ref: WorkerRef, bucket: string): Promise<Check> {
  try {
    const state = await bucketState(world, ref, bucket);
    if (state === 'ok') {
      return await reachCheck(world, ref, bucket);
    }
    if (state === 'off') {
      return wrong(R2_OFF_MESSAGE);
    }
    return wrong(`The bucket ${bucket} is missing. Run npx openmind-host create to make it.`);
  } catch (error) {
    if (error instanceof Stopped) {
      return wrong(error.message);
    }
    throw error;
  }
}

async function probeDoor(world: World, ref: WorkerRef, now: WorkerNow | null): Promise<Probe> {
  if (now?.kind !== 'openmind') {
    return { state: null, address: null, why: workerGap(now), error: null };
  }
  const address = knownAddress(now.hosted);
  if (address === null) {
    return {
      state: null,
      address: null,
      why: 'the instance has no address written down yet. Run npx openmind-host create again to finish it',
      error: null,
    };
  }
  try {
    const state = await withDoor(world, { ...ref, address, bucket: now.hosted.bucket }, stateNow);
    return { state, address, why: null, error: null };
  } catch (error) {
    if (error instanceof Stopped) {
      return { state: null, address, why: null, error: error.message };
    }
    throw error;
  }
}

function unchecked(probe: Probe, phrase: string): Check {
  if (probe.why !== null) {
    return look(`${phrase} because ${probe.why}.`);
  }
  return look(`${phrase} because the instance did not answer.`);
}

function answersCheck(probe: Probe): Check {
  if (probe.state !== null) {
    return good('The instance answered.');
  }
  if (probe.why !== null) {
    return look(`Whether the instance answers was not checked because ${probe.why}.`);
  }
  if (probe.error !== null) {
    return wrong(probe.error);
  }
  return wrong(
    'The instance did not answer. Run npx openmind-host create to install the same release again. If that does not help, run go-back or upgrade.',
  );
}

async function connectionCheck(world: World, probe: Probe): Promise<Check> {
  if (probe.address === null) {
    return unchecked(probe, 'Whether connections withstand quantum computers was not checked');
  }
  const seen = await world.key_exchange(httpBase(probe.address));
  if (seen === 'post-quantum') {
    return good(
      'Connections to the instance withstand quantum computers. Staff with an older browser are refused.',
    );
  }
  if (seen === 'older') {
    return wrong(
      'The instance only takes connections that a quantum computer could open later, so nobody who works at the studio can come in. In the Cloudflare dashboard, open the domain, then SSL/TLS, then Edge Certificates, and turn on TLS 1.3. If it is on, a firewall between this computer and Cloudflare may do this: try from another network.',
    );
  }
  return look(
    'Whether connections to the instance withstand quantum computers could not be seen from here. Try from a network without a proxy.',
  );
}

function databaseCheck(probe: Probe): Check {
  const state = probe.state;
  if (state === null) {
    return unchecked(probe, 'The database was not checked');
  }
  if (state.database === 'ready') {
    return good('The database is ready.');
  }
  const fault = state.fault ?? 'it gave no reason.';
  return wrong(
    `The database was refused: ${fault} Run npx openmind-host go-back to return to the release before, or upgrade to install a newer one.`,
  );
}

function setupCheck(probe: Probe): Check {
  const state = probe.state;
  if (state === null) {
    return unchecked(probe, 'The set-up was not checked');
  }
  if (state.is_set_up === null) {
    return look('The set-up was not checked because the database was refused.');
  }
  if (state.is_set_up) {
    return good('The instance is set up.');
  }
  if (probe.address === null) {
    return look('The instance is not set up yet. Run npx openmind-host create to finish it.');
  }
  return look(
    `The instance is not set up yet. Open ${setUpAddress(probe.address)} with the set-up code that create printed.`,
  );
}

function emailCheck(probe: Probe): Check {
  const state = probe.state;
  if (state === null) {
    return unchecked(probe, 'The address to send from was not checked');
  }
  if (state.sends_email) {
    return good('An address to send from is set.');
  }
  return look(
    'No address to send from is set, so emails cannot go out. Open Settings in your Openmind, then Variables and secrets, and set EMAIL_FROM.',
  );
}

function backupAgeCheck(world: World, newest: string): Check {
  const made = Date.parse(newest);
  if (Number.isNaN(made) || world.now() - made > BACKUP_LIMIT_MS) {
    return wrong(
      `The newest good backup is older than 36 hours: it was made at ${newest}. Run npx openmind-host backup to make one now. If that fails too, look at the logs of the Worker in the Cloudflare dashboard.`,
    );
  }
  return good(`The newest good backup was made at ${newest}, less than 36 hours ago.`);
}

function noBackupCheck(state: InstanceState): Check {
  if (state.is_set_up === true) {
    return wrong('There is no good backup yet. Run npx openmind-host backup to make one.');
  }
  return look('There is no good backup yet because the instance is not set up.');
}

function backupCheck(world: World, probe: Probe): Check {
  const state = probe.state;
  if (state === null) {
    return unchecked(probe, 'The newest backup was not checked');
  }
  const facts = state.backup;
  if (facts === null) {
    if (state.database === 'refused') {
      return look('The newest backup was not checked because the database was refused.');
    }
    return look('The newest backup was not checked because the instance did not say how it is.');
  }
  if (facts.is_failing) {
    return wrong(
      'The last backup, or the trial of one, failed. It is tried again by itself. Run npx openmind-host backup to try now. If that fails too, look at the logs of the Worker in the Cloudflare dashboard.',
    );
  }
  if (facts.newest_good_at === null) {
    return noBackupCheck(state);
  }
  return backupAgeCheck(world, facts.newest_good_at);
}

/** Only said when something is held, because most instances were never restored. */
function heldCheck(probe: Probe): readonly Check[] {
  if ((probe.state?.held ?? null) === null) {
    return [];
  }
  return [
    wrong(
      'A backup was restored, and what may have been done since then is still held. Bills, reminders and other timed work stand still. Run npx openmind-host held to see it and to go on.',
    ),
  ];
}

function wayBackCheck(world: World, probe: Probe): readonly Check[] {
  const words = wayBackWords(probe.state?.way_back ?? null, world.now());
  return words === null ? [] : [good(words)];
}

async function releaseCheck(
  world: World,
  trust: readonly string[],
  current: string | null,
): Promise<Check> {
  const newest = await newestRelease(world, trust);
  if (newest === null) {
    return look(
      'Could not ask GitHub whether a newer release is out. Check your connection and run doctor again.',
    );
  }
  if (current === null) {
    return look(
      `The newest release on GitHub is ${newest.version}, but this instance did not say which release it runs. Run npx openmind-host create or upgrade.`,
    );
  }
  if (compareVersions(newest.version, current) > 0) {
    const security =
      newest.is_security === true ? ' This is a security release, so install it soon.' : '';
    return look(
      `A newer release, ${newest.version}, is out. Run npx openmind-host upgrade to install it.${security}`,
    );
  }
  return good(`The instance has the newest release, ${current}.`);
}

const UNCHECKED: readonly string[] = [
  'The Worker was not checked',
  'The secrets were not checked',
  'The bucket was not checked',
  'Whether the instance answers was not checked',
  'Whether connections withstand quantum computers was not checked',
  'The database was not checked',
  'The set-up was not checked',
  'The address to send from was not checked',
  'The newest backup was not checked',
];

function reportUnchecked(world: World, why: string): void {
  for (const phrase of UNCHECKED) {
    report(world, look(`${phrase} because ${why}.`));
  }
}

function currentRelease(now: WorkerNow | null, probe: Probe): string | null {
  if (probe.state !== null && probe.state.release !== null) {
    return probe.state.release;
  }
  return now?.kind === 'openmind' ? now.release : null;
}

/** Checks an instance, says what to do about each thing, and changes only the short-lived key. */
export async function doctor(world: World, options: DoctorOptions): Promise<number> {
  const results: boolean[] = [];
  const mark = (check: Check): void => {
    results.push(report(world, check));
  };
  const signed = await signInCheck(world, options.account);
  mark(signed.check);
  if (signed.account === null) {
    reportUnchecked(world, 'you are not signed in to Cloudflare');
    mark(await releaseCheck(world, options.trust, null));
    return 1;
  }
  const ref = workerRef(options.name, signed.account);
  const worker = await workerCheck(world, ref);
  mark(worker.check);
  mark(await secretsCheck(world, ref, worker.now));
  const bucket =
    worker.now?.kind === 'openmind' ? worker.now.hosted.bucket : `${options.name}-files`;
  mark(await bucketCheck(world, ref, bucket));
  const probe = await probeDoor(world, ref, worker.now);
  mark(answersCheck(probe));
  mark(await connectionCheck(world, probe));
  mark(databaseCheck(probe));
  mark(setupCheck(probe));
  mark(emailCheck(probe));
  mark(backupCheck(world, probe));
  const copied = ledgerWords(probe.state?.ledger ?? null);
  for (const check of [...copied, ...wayBackCheck(world, probe), ...heldCheck(probe)]) {
    mark(check);
  }
  mark(await releaseCheck(world, options.trust, currentRelease(worker.now, probe)));
  return results.includes(true) ? 1 : 0;
}
