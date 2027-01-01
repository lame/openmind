import { Stopped } from '../stopped.ts';
import type { World } from '../world.ts';
import { preview, throughDoor } from './restore.ts';

/** Options of rebuild. */
export interface RebuildOptions {
  readonly name: string;
  readonly account: string | undefined;
  /** As the person typed it. Without one, it is the newest state. */
  readonly at: string | undefined;
}

/** Options of ledger-anew. */
export interface AnewOptions {
  readonly name: string;
  readonly account: string | undefined;
  /** Without it, nothing is changed. */
  readonly yes: boolean;
}

const WHY_NOT: Readonly<Record<string, string>> = {
  running:
    'Another rebuild, a restore or a check of a backup is running. Wait some minutes and run the same command again.',
  no_ledger:
    'This instance has no copy with another company, or its settings are not whole. Run npx openmind-host doctor to see what is missing. After a new installation, give the Worker the same LEDGER_BUCKET, LEDGER_REGION, LEDGER_KEY_ID and LEDGER_KEY as before.',
  no_copy:
    'There is no whole full copy from before this moment with the other company. Choose a later moment. If none works, look whether the root secret is the one from the recovery sheet.',
  needs_newer_release:
    'A newer release wrote there. Run npx openmind-host upgrade first, then the same command again.',
  torn: 'The changes do not go on without a gap up to this moment.',
};

const TIME = /^\d{4}-\d{2}-\d{2}[T ]\d{2}:\d{2}(?::\d{2}(?:\.\d{1,9})?)?(?:Z|[+-]\d{2}:\d{2})?$/u;

/** The time as the instance wants it. Without a zone, the clock of this computer counts. */
export function momentOf(typed: string): string | null {
  if (!TIME.test(typed)) {
    return null;
  }
  const moment = new Date(typed.replace(' ', 'T'));
  // 31 February would quietly become a day in March.
  const day = new Date(`${typed.slice(0, 10)}T00:00:00Z`);
  const isDay = !Number.isNaN(day.getTime()) && day.toISOString().startsWith(typed.slice(0, 10));
  return isDay && !Number.isNaN(moment.getTime()) ? moment.toISOString() : null;
}

function refused(why: string, file: string | null, goodUntil: string | null): Stopped {
  const words = [WHY_NOT[why] ?? `The instance refused: ${why}.`];
  if (file !== null) {
    words.push(`This file is missing, damaged or not from here: ${file}.`);
  }
  if (goodUntil !== null) {
    words.push(`Up to ${goodUntil} all is there, so try --at ${goodUntil}.`);
  }
  words.push('Nothing was changed.');
  return new Stopped(words.join(' '));
}

/** Makes a backup from the copy with the other company, and shows what it would bring back. */
export async function rebuild(world: World, options: RebuildOptions): Promise<number> {
  const at = options.at === undefined ? null : momentOf(options.at);
  if (options.at !== undefined && at === null) {
    throw new Stopped(
      'After --at comes a day and a time, such as "2027-01-05 14:30". Without a zone at the end it is the time of this computer.',
    );
  }
  return await throughDoor(world, options, async (door) => {
    const which = at === null ? 'the newest state' : `the state of ${at}`;
    world.say(
      `Puts together ${which} from the copy with the other company, in a database of its own. This can take many minutes, and nothing of today changes.`,
    );
    const answer = await door.rebuild(at);
    if (answer.outcome === 'refused') {
      throw refused(answer.why, answer.file, answer.good_until);
    }
    const id = answer.backup_id;
    world.say(`It is among the backups now. The last change in it is from ${answer.shows_at}.`);
    if (answer.begins_anew_at !== null) {
      world.say(
        `The copy began anew at ${answer.begins_anew_at} and had no full copy before the moment you asked for. What changed in between is not in this backup.`,
      );
    }
    if (answer.erased_since > 0) {
      world.say(
        `${answer.erased_since} clients were deleted after that. They are in it, and a restore deletes them again at once.`,
      );
    }
    if (answer.has_doubles) {
      world.say(
        'Someone wrote a second file under a name that was taken already. The first one was used. Find out who has the key of the other company.',
      );
    }
    if (answer.is_passed_over) {
      world.say(
        'Something newer lies there that does not open with the root secret of this instance. It is damaged, or another instance writes there, and it was passed over.',
      );
    }
    world.say(
      'If everything was lost: a client who was deleted in the last hour before that may have come back. Delete them again after the restore.',
    );
    await preview(world, door, id);
    world.say(
      `Nothing was changed. To restore it: npx openmind-host restore --backup ${id} --yes. It is removed again after a day.`,
    );
  });
}

/** Begins the copy with the other company again with a new full copy. */
export async function ledgerAnew(world: World, options: AnewOptions): Promise<number> {
  if (!options.yes) {
    world.say(
      'This begins the copy with the other company again, with a new full copy from a backup that is made now. What is there stays for at least 90 days, and until the new one has passed its first weekly check.',
    );
    world.say('Do it once you know why the last check failed. Nothing was changed yet.');
    world.say('To go on: npx openmind-host ledger-anew --yes');
    return 0;
  }
  return await throughDoor(world, options, async (door) => {
    if (!(await door.beginAnew())) {
      throw new Stopped(`${WHY_NOT['no_ledger'] ?? ''} Nothing was changed.`);
    }
    world.say(
      'The copy begins again. Run npx openmind-host doctor in a quarter of an hour: it says whether the full copy is there.',
    );
  });
}
