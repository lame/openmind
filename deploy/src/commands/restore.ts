import { resolveAccount } from '../cloudflare.ts';
import { withDoor, type Door, type InstanceState } from '../door.ts';
import {
  TOO_OLD,
  type CanRestore,
  type HeldKind,
  type HeldThen,
  type KeptBackup,
  type TableThen,
} from '../restore-door.ts';
import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { addressFor, backupFirst, openmindAt, stateNow, workerRef } from './common.ts';

/** The instance starts anew after a restore. */
const ANEW_MS = 60_000;

/** Options of restore. */
export interface RestoreOptions {
  readonly name: string;
  readonly account: string | undefined;
  /** Without one, the backups are listed. */
  readonly backup: string | undefined;
  /** Without it, nothing is changed. */
  readonly yes: boolean;
  readonly without_backup: boolean;
  /** The other side of a move is lost for good, and the person typed the words to say so. */
  readonly other_side_is_gone: boolean;
}

/** Options of held. */
export interface HeldOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly then: HeldThen | undefined;
}

const WHY_NOT: Readonly<Record<string, string>> = {
  running:
    'Another restore is running, or a backup is being tried, so this one did not start. Wait a few minutes, and look at the data before you restore again.',
  not_there:
    'There is no backup with this id. Run npx openmind-host restore to see those there are.',
  not_open:
    'This backup does not open. It was sealed with another root secret, or it is damaged. Put the root secret from the recovery sheet of that time in place, or choose another backup.',
  needs_newer_release:
    'A newer release made this backup. Run npx openmind-host upgrade first, then restore it.',
  not_finished: 'This backup was never finished. Choose another one.',
  different:
    'This backup was tried in an empty database first, and not everything came back. So it was not used. Choose another one.',
  no_fresh_backup:
    'The data of today is in no backup yet. Run the same command again, or add --without-backup if today’s data may be lost.',
  newest_first:
    'Another backup was restored here before. What happened after that one was made is known only to the newest backup from before that restore, for example which money went back. So restore that one first, and then this one. npx openmind-host restore lists them. With --without-backup it goes on anyway, and then look yourself at what was paid back or used.',
  moving:
    'This instance is an old side of a move and stands still, or has moved, so a backup cannot be restored here. Let the move go first, or restore it at the new address.',
  other_side_answers:
    'The other side of the move answered, so it is still there. A restore here would lose what was written there.',
};

/** What a person types to say that the other side of a move is gone. */
const GONE_WORDS = 'the other side is gone';

async function confirmGone(world: World): Promise<void> {
  world.say(
    'The other side of the move is lost for good. Everything written there since it was last copied is lost with it, and the bills, emails and other timed work are held until you have looked.',
  );
  world.say(
    'Be sure of it first, and delete what is left of the other side. If it comes back, both take bookings, and nobody can bring the two together again.',
  );
  world.say(`To go on, type these words: ${GONE_WORDS}`);
  const typed = (await world.read_line()).trim();
  if (typed !== GONE_WORDS) {
    throw new Stopped('The words did not match. Nothing was changed.');
  }
}

/** What people call the kinds that are held most. The others are named as the program does. */
const KINDS: Readonly<Record<string, string>> = {
  SendCampaign: 'emails of a campaign',
  SendNumbers: 'emails with the numbers of a week or month',
  SendReceipt: 'receipts',
  SendText: 'text messages',
  TellOfBookings: 'emails about bookings',
  TellOfBill: 'bills of private sessions',
  TellOfTrouble: 'emails to owners about the installation',
  TellOfRequest: 'emails about requests for private sessions',
  RemindOfVisit: 'reminders of a visit',
  FollowPayment: 'card payments that were on their way',
  FollowRefund: 'refunds that were on their way',
};

function stateText(can: CanRestore): string {
  if (can === 'restore') {
    return 'can be restored';
  }
  if (can === 'not_open') {
    return 'does not open with the root secret of this instance';
  }
  return can === 'not_finished' ? 'was never finished' : 'needs a newer release';
}

function sayList(world: World, kept: readonly KeptBackup[]): void {
  if (kept.length === 0) {
    world.say('There is no backup in the bucket of this instance.');
    return;
  }
  world.say('The backups in the bucket of this instance, the newest first:');
  for (const one of kept) {
    world.say(`  ${one.backup_id}  made at ${one.made_at}, ${stateText(one.can)}`);
  }
  world.say('To see what one would bring back: npx openmind-host restore --backup <id>');
}

function refused(why: string): Stopped {
  const text = WHY_NOT[why] ?? `The instance refused: ${why}.`;
  return new Stopped(`${text} Nothing was changed.`);
}

function sayTables(world: World, tables: readonly TableThen[]): void {
  const changed = tables.filter((one) => one.rows_now !== one.rows_then);
  if (changed.length === 0) {
    world.say('It holds as many rows of each kind as there are now.');
    return;
  }
  world.say('Where the number of rows differs:');
  for (const one of changed) {
    world.say(`  ${one.table}: ${one.rows_now ?? 'unknown'} now, ${one.rows_then} in the backup`);
  }
}

/** Shows what a backup would bring back. */
export async function preview(world: World, door: Door, id: string): Promise<void> {
  const { backup, tables } = await door.preview(id);
  if (backup.can !== 'restore') {
    throw refused(backup.can);
  }
  world.say(`The backup ${id} was made at ${backup.made_at}.`);
  sayTables(world, tables);
  world.say('A restore puts all of it in the place of what is there now. After it:');
  world.say('  Everything that was entered or changed since the backup is gone from Openmind.');
  world.say('  Everyone has to sign in again.');
  world.say(
    '  What was due by now is held until you have looked, so nothing is sent or charged twice.',
  );
}

function sayDone(world: World, memberships: number, knowsToday: boolean): void {
  world.say('The backup is in place. Please check these things now:');
  world.say(
    '  Compare the payments and refunds since the backup in the dashboard of your card provider with the orders here. What was paid since is not known here any more.',
  );
  world.say(
    '  Give passes and gift cards again that were bought since. A client who is newer than the backup is gone together with their credit, so give that again too. If an order shows as partly refunded, look whether its pass is there. Look at the next pay statement of each person before you release it, because classes and hours since the backup are missing.',
  );
  if (memberships > 0) {
    world.say(
      `  ${memberships} memberships wait for a person, because they were due, changed or ended since the backup. Look at each one in the office. End it if they have left. Otherwise choose Go on charging, and look whether the pass of this month is there.`,
    );
  }
  world.say('  Sign in to connected apps again if they ask for it.');
  world.say(
    '  If this was the wrong backup, first restore the newest one from before this restore, and then the right one.',
  );
  if (!knowsToday) {
    world.say(
      '  The data of today could not be read, or was not of this company. So nothing of these is known any more:',
    );
    world.say(
      '    Which months were paid. Go on charging charges the month that runs now, also if it was paid. Look at your card provider first.',
    );
    world.say(
      '    Who left the team, and who changed how they sign in. Look at who works here and what they may do.',
    );
    world.say(
      '    Which money went back or was used: refunds, gift cards, credit, ended passes and paid wages. All of it could be given once more. Look at your card provider and your own notes before you pay anything back.',
    );
    world.say(
      '    Which email addresses, guardians, archived people and websites were removed or changed. They can sign in or act again as before.',
    );
    world.say('    Who asked to get no more emails. They may get them again.');
  }
  world.say('Then run npx openmind-host held to see what is held, and to go on.');
}

async function replace(
  world: World,
  door: Door,
  options: RestoreOptions,
  id: string,
): Promise<void> {
  const state = await stateNow(door);
  if (state === null) {
    throw new Stopped(
      'The instance does not answer, so nothing can be restored in it. Run npx openmind-host doctor to see what is wrong.',
    );
  }
  await backupFirst(world, door, state, options.without_backup);
  // An instance that is not set up has nothing to lose.
  const without = options.without_backup || state.is_set_up === false;
  world.say('The backup is tried in an empty database first. This can take some minutes.');
  const answer = await door.restore(id, without, options.other_side_is_gone);
  if (answer.outcome === 'refused') {
    throw refused(answer.why);
  }
  const isBack = (now: InstanceState): boolean =>
    now.database === 'ready' && now.is_set_up === true;
  const { is_wanted: isReady } = await door.wait(ANEW_MS, isBack);
  sayDone(world, answer.memberships_held, answer.knows_today);
  if (!isReady) {
    throw new Stopped(
      'But the instance does not answer as it should yet. Run npx openmind-host doctor in a minute.',
    );
  }
}

/** Opens the door of this instance, and closes it after the work. */
export async function throughDoor(
  world: World,
  options: { readonly name: string; readonly account: string | undefined },
  work: (door: Door) => Promise<void>,
): Promise<number> {
  const ref = workerRef(options.name, await resolveAccount(world, options.account));
  const { hosted } = await openmindAt(world, ref);
  const place = { ...ref, address: addressFor(hosted), bucket: hosted.bucket };
  await withDoor(world, place, work);
  return 0;
}

/** Lists the backups, shows what one would bring back, or puts it in the place of the data. */
export async function restore(world: World, options: RestoreOptions): Promise<number> {
  const id = options.backup;
  return await throughDoor(world, options, async (door) => {
    if (id === undefined) {
      const kept = await door.backups();
      if (kept === null) {
        throw new Stopped(TOO_OLD);
      }
      sayList(world, kept);
      return;
    }
    await preview(world, door, id);
    if (options.yes) {
      if (options.other_side_is_gone) {
        await confirmGone(world);
      }
      await replace(world, door, options, id);
      return;
    }
    world.say(`Nothing was changed. To restore it: npx openmind-host restore --backup ${id} --yes`);
  });
}

function sayHeld(world: World, held: readonly HeldKind[]): void {
  world.say('Since the restore, bills, reminders and other timed work stand still.');
  for (const { kind, count } of held) {
    world.say(`  ${count} held: ${KINDS[kind] ?? kind}`);
  }
  world.say(
    'These were due between the backup and the restore, so most were probably done before.',
  );
  world.say(
    '  npx openmind-host held --then drop   never sends these messages, calls off the campaigns among them, and goes on with the timed work',
  );
  world.say(
    '  npx openmind-host held --then send   sends them now, or at the time they were planned for, and goes on with the timed work',
  );
}

/** Shows what a restore holds, or lets it go. */
export async function held(world: World, options: HeldOptions): Promise<number> {
  const { then } = options;
  return await throughDoor(world, options, async (door) => {
    const waits = (await stateNow(door))?.held ?? null;
    if (waits === null) {
      world.say('Nothing is held.');
      return;
    }
    if (then === undefined) {
      sayHeld(world, waits);
      return;
    }
    await door.letGo(then);
    world.say(
      then === 'send'
        ? 'What was held goes out, and the timed work goes on.'
        : 'No message of then is sent, and the timed work goes on.',
    );
  });
}
