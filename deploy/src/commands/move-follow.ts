import type { Door, InstanceState } from '../door.ts';
import { bytesText } from '../bytes-text.ts';
import type {
  MoveDoor,
  MoveNewState,
  MoveRefused,
  MoveReport,
  MoveStanding,
} from '../move-door.ts';
import { moveSentence } from '../move-words.ts';
import { httpBase } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';

const EMAIL_TRIES = 3;
const REHEARSAL_POLL_MS = 5_000;
const REHEARSAL_LIMIT_MS = 70 * 60 * 1000;
const GO_POLL_MS = 3_000;
const GO_LIMIT_MS = 90 * 60 * 1000;
const DONE_WAIT_MS = 60_000;
const LOOK_AGAIN_MS = 2_000;
const SILENCE_LIMIT_MS = 15 * 60 * 1000;
const PROGRESS_EVERY_MS = 60_000;
const WORTHLESS: readonly string[] = ['not_there', 'not_taken', 'over', 'wrong_root_key'];

/** A normal end that is not a failure, such as stopping for today or a finished move. */
class Finished extends Error {
  readonly exit: number;

  constructor(exit: number) {
    super('');
    this.exit = exit;
  }
}

interface Told {
  key: string | null;
}

interface Follow {
  readonly world: World;
  readonly door: Door;
  readonly address: string;
  readonly told: Told;
}

export function refusalText(answer: MoveRefused): string {
  const word = answer.reason ?? answer.code;
  return moveSentence(word) ?? moveSentence(answer.code) ?? `The instance refused: ${word}.`;
}

function noteFault(world: World, told: Told, standing: MoveStanding): void {
  if (standing.fault === null) {
    told.key = null;
    return;
  }
  const key = `${standing.state}:${standing.fault}:${standing.tries}`;
  if (told.key === key) {
    return;
  }
  told.key = key;
  world.say(moveSentence(standing.fault) ?? `The old instance reported ${standing.fault}.`);
}

function faultStop(fault: string): Stopped | null {
  if (fault === 'needs_newer_release') {
    return new Stopped('Run npx openmind-host upgrade, then run npx openmind-host move-in again.');
  }
  if (WORTHLESS.includes(fault)) {
    return new Stopped(
      'The ticket is worth nothing any more. Run npx openmind-host move-in --forget first, then make a new ticket in the app of the old instance and run this command again with it.',
    );
  }
  return null;
}

function stopForToday(world: World): Finished {
  world.say(
    'Nothing was moved. Run npx openmind-host move-in again to go on from where it stands.',
  );
  return new Finished(0);
}

async function askAndRehearse(world: World, door: MoveDoor): Promise<void> {
  for (let tries = 0; tries < EMAIL_TRIES; tries += 1) {
    if (tries === 0) {
      world.say(
        'From which address will this studio send emails? Type one such as hello@example.com, or leave the line empty if it sends none.',
      );
      world.say(
        'Its domain has to be set up for sending in this Cloudflare account. The owner who made the ticket will get a test email with a code.',
      );
    } else {
      world.say('Type the address again, or leave the line empty if the studio sends none:');
    }
    const typed = (await world.read_line()).trim();
    const answer = await door.rehearse(typed === '' ? null : typed);
    if (answer.kind === 'standing') {
      return;
    }
    if (answer.kind === 'silent') {
      world.say('The test email could not be sent, or the old instance did not answer.');
      continue;
    }
    if (answer.reason === 'wrong_email') {
      world.say('That is not an email address.');
      continue;
    }
    if (answer.reason === 'over') {
      return;
    }
    throw new Stopped(refusalText(answer));
  }
  throw new Stopped(
    'No test email was sent after 3 tries. Run npx openmind-host move-in again to try again.',
  );
}

function saySettings(world: World, report: MoveReport): void {
  const names = report.settings_not_travelling;
  if (names.length === 0) {
    world.say('No settings at Cloudflare need to be made again.');
    return;
  }
  world.say(
    `These settings are made at Cloudflare and do not travel: ${names.join(', ')}. Set them there again.`,
  );
}

function sayPasskeys(world: World, people: number): void {
  if (people === 0) {
    return;
  }
  if (people === 1) {
    world.say(
      '1 person can sign in only with a passkey. They need another way first; the old app shows their name.',
    );
    return;
  }
  world.say(
    `${people} people can sign in only with a passkey. They need another way first; the old app shows their names.`,
  );
}

function sayReport(world: World, report: MoveReport): void {
  const rows = report.tables.reduce((sum, table) => sum + table.rows, 0);
  const seconds = report.backup_seconds + report.trial_seconds;
  const minutes = Math.min(60, Math.ceil(seconds / 60));
  world.say(
    `The rehearsal compared ${report.tables.length} tables with ${rows} rows in all, ${report.files} files and ${bytesText(report.bytes)}.`,
  );
  if (minutes >= 60) {
    world.say('The studio will stand still for about an hour at most.');
  } else {
    world.say(
      `The studio will stand still for about ${minutes} ${minutes === 1 ? 'minute' : 'minutes'}.`,
    );
  }
  saySettings(world, report);
  sayPasskeys(world, report.passkey_only_people);
  world.say('After the move:');
  world.say('  Sign-in with Google and others must allow the new address.');
  world.say('  So must the Turnstile widget at Cloudflare, if payments are checked for robots.');
  world.say(
    '  Own websites, phone numbers and flag addresses still work through the old address until it is deleted.',
  );
  world.say('  Everyone signs in again.');
}

async function finishIfSetUp(world: World, door: Door, address: string): Promise<void> {
  const wanted = (state: InstanceState): boolean =>
    state.is_set_up === true && state.moving === null;
  const { state, is_wanted } = await door.wait(DONE_WAIT_MS, wanted);
  if (!is_wanted || state === null) {
    throw new Stopped(
      'The move is not finished, and the instance no longer says where it stands. Run npx openmind-host doctor to see what is wrong.',
    );
  }
  world.say(`The studio is now at ${httpBase(address)}.`);
  world.say(
    'Everyone signs in again there, with their password and an authenticator app or a recovery code.',
  );
  world.say('The old address passes visitors on to the new address.');
  world.say('Keep the old instance for 90 days before you delete it.');
}

async function awaitStanding(follow: Follow): Promise<MoveStanding> {
  const { world, door, address } = follow;
  let silentSince: number | null = null;
  for (;;) {
    const answer = await door.standing();
    if (answer === null) {
      await finishIfSetUp(world, door, address);
      throw new Finished(0);
    }
    if (answer.kind === 'standing') {
      if (answer.standing !== null) {
        return answer.standing;
      }
      await finishIfSetUp(world, door, address);
      throw new Finished(0);
    }
    if (answer.kind === 'silent') {
      const now = world.now();
      silentSince ??= now;
      if (now - silentSince >= SILENCE_LIMIT_MS) {
        throw new Stopped(
          'The instance does not answer. Run npx openmind-host move-in again to look at where it stands. The move itself goes on without this command.',
        );
      }
      await world.wait(LOOK_AGAIN_MS);
      continue;
    }
    silentSince = null;
    if (answer.code === 'not_found') {
      await finishIfSetUp(world, door, address);
      throw new Finished(0);
    }
    throw new Stopped(refusalText(answer));
  }
}

async function pollRehearsing(follow: Follow, start: MoveStanding): Promise<MoveStanding> {
  const { world } = follow;
  const began = world.now();
  let lastFiles = start.files;
  let lastBytes = start.bytes;
  let toldAt = began - PROGRESS_EVERY_MS;
  for (;;) {
    if (world.now() - began >= REHEARSAL_LIMIT_MS) {
      throw new Stopped(
        'The rehearsal has not finished after 70 minutes. Run npx openmind-host move-in again to look at where it stands.',
      );
    }
    await world.wait(REHEARSAL_POLL_MS);
    const now = await awaitStanding(follow);
    if (now.state !== 'rehearsing') {
      return now;
    }
    const changed = now.files !== lastFiles || now.bytes !== lastBytes;
    if (changed && world.now() - toldAt >= PROGRESS_EVERY_MS) {
      toldAt = world.now();
      lastFiles = now.files;
      lastBytes = now.bytes;
      world.say(`So far the rehearsal copied ${now.files} files and ${now.bytes} bytes.`);
    }
  }
}

function stateLine(state: MoveNewState): string | null {
  if (state === 'going') {
    return 'The old studio is stopping.';
  }
  if (state === 'copying') {
    return 'It stands still and is copied.';
  }
  if (state === 'arrived') {
    return 'Everything has arrived, and the old one is asked to give over.';
  }
  return null;
}

async function pollGoing(follow: Follow, start: MoveStanding): Promise<MoveStanding> {
  const { world } = follow;
  const began = world.now();
  let current = start;
  let toldState: string | null = null;
  for (;;) {
    const line = stateLine(current.state);
    if (line === null) {
      if (current.fault !== null) {
        noteFault(world, follow.told, current);
        world.say('The old studio goes on working as before.');
      }
      return current;
    }
    if (current.state !== toldState) {
      toldState = current.state;
      world.say(line);
    }
    if (world.now() - began >= GO_LIMIT_MS) {
      throw new Stopped(
        'The move has not finished after 90 minutes. Run npx openmind-host move-in again to look at where it stands.',
      );
    }
    await world.wait(GO_POLL_MS);
    current = await awaitStanding(follow);
  }
}

async function sendGo(
  follow: Follow,
  code: string | null,
): Promise<'done' | 'again' | 'code_over'> {
  const { world, door } = follow;
  const answer = await door.go(code);
  if (answer.kind === 'standing') {
    return 'done';
  }
  if (answer.kind === 'silent') {
    world.say('The instance did not answer. Looking at where it stands.');
    return 'done';
  }
  if (answer.code === 'wrong_code') {
    world.say('That code is not right. Type it again.');
    return 'again';
  }
  if (answer.code === 'code_over') {
    return 'code_over';
  }
  throw new Stopped(refusalText(answer));
}

async function goFlow(follow: Follow, standing: MoveStanding): Promise<void> {
  const { world, door } = follow;
  if (standing.email_from === null || standing.is_email_confirmed) {
    const outcome = await sendGo(follow, null);
    if (outcome === 'again') {
      throw new Stopped(
        'The instance wants a code for the test email. Run npx openmind-host move-in again to receive one.',
      );
    }
    if (outcome === 'code_over') {
      world.say('The code has run out. A new rehearsal is needed for a new code.');
      await askAndRehearse(world, door);
    }
    return;
  }
  for (;;) {
    world.say('Type the code from the test email that the owner received.');
    const code = (await world.read_line()).trim();
    const outcome = await sendGo(follow, code);
    if (outcome === 'done') {
      return;
    }
    if (outcome === 'again') {
      continue;
    }
    world.say('The code has run out. A new rehearsal is needed for a new code.');
    await askAndRehearse(world, door);
    return;
  }
}

async function rehearsedFlow(follow: Follow, standing: MoveStanding): Promise<void> {
  const { world, door } = follow;
  const report = standing.report;
  if (report?.is_equal !== true) {
    world.say('The rehearsal did not come back equal, so nothing was moved.');
    world.say('Type again to rehearse once more, or anything else to stop for today.');
    const choice = (await world.read_line()).trim();
    if (choice === 'again') {
      await askAndRehearse(world, door);
      return;
    }
    throw stopForToday(world);
  }
  sayReport(world, report);
  world.say(
    'Type move to go ahead, again to rehearse once more, or anything else to stop for today.',
  );
  const choice = (await world.read_line()).trim();
  if (choice === 'again') {
    await askAndRehearse(world, door);
    return;
  }
  if (choice !== 'move') {
    throw stopForToday(world);
  }
  await goFlow(follow, standing);
}

async function followMove(world: World, door: Door, address: string): Promise<void> {
  const follow: Follow = { world, door, address, told: { key: null } };
  let standing: MoveStanding | null = null;
  for (;;) {
    standing ??= await awaitStanding(follow);
    const current = standing;
    if (current.state === 'ready' || current.state === 'rehearsed') {
      noteFault(world, follow.told, current);
      const stop = current.fault === null ? null : faultStop(current.fault);
      if (stop !== null) {
        throw stop;
      }
    }
    if (current.state === 'ready') {
      await askAndRehearse(world, door);
      standing = null;
    } else if (current.state === 'rehearsing') {
      world.say('The rehearsal is running. The old studio works on as before.');
      standing = await pollRehearsing(follow, current);
    } else if (current.state === 'rehearsed') {
      await rehearsedFlow(follow, current);
      standing = null;
    } else {
      standing = await pollGoing(follow, current);
    }
  }
}

/** Follows the move until it is done or a person stops for today. */
export async function runFollow(world: World, door: Door, address: string): Promise<number> {
  try {
    await followMove(world, door, address);
  } catch (error) {
    if (error instanceof Finished) {
      return error.exit;
    }
    throw error;
  }
  return 0;
}
