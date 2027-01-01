import { putSecrets, resolveAccount } from '../cloudflare.ts';
import { withDoor, type Door } from '../door.ts';
import type { LedgerTo } from '../ledger-state.ts';
import { TOO_OLD, type TriedRule } from '../restore-door.ts';
import { isRootSecret } from '../secrets.ts';
import { Stopped } from '../stopped.ts';
import { rootKeyName } from '../ticket.ts';
import type { World } from '../world.ts';
import { addressFor, openmindAt, stateNow, workerRef } from './common.ts';

const SECRETS_MS = 60_000;
/** A new key works at Amazon only after some seconds. */
const TRIES = 4;
const BETWEEN_MS = 10_000;

/** The next run finds the new bucket in the settings already, and takes it for the same one. */
const NEEDS_ALL =
  'This is another bucket than before, and it has no full copy yet. Once the settings are right and in use, also run npx openmind-host ledger-anew --yes, or nothing can be rebuilt from it until the next weekly copy.';

/** Options of ledger-on. Without a bucket, it only tries the rules again. */
export interface LedgerOnOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly bucket: string | undefined;
  readonly region: string | undefined;
  /** The file with the key, as Amazon gives it. */
  readonly key_file: string | undefined;
}

interface Settings extends Record<string, string> {
  readonly LEDGER_BUCKET: string;
  readonly LEDGER_REGION: string;
  readonly LEDGER_KEY_ID: string;
  readonly LEDGER_KEY: string;
}

const RULES: Readonly<Record<string, readonly [good: string, bad: string]>> = {
  takes_files: [
    'It takes files with a lock, and gives them back.',
    'It does not take a file with a lock. Look whether the bucket, the region and the key belong together, and whether the bucket was made with the template.',
  ],
  each_name_once: [
    'Nobody can write over a file.',
    'A file could be written over. The rule "EachNameOnlyOnce" of the bucket is missing.',
  ],
  only_locked: [
    'It takes no file without a lock.',
    'It takes files without a lock. The rule "NothingWithoutALock" of the bucket is missing.',
  ],
  no_longer_lock: [
    'Nobody can lock files for years.',
    'Files could be locked for years, and then a deleted client would stay there. The rule "NoLockForLonger" of the bucket is missing.',
  ],
  marked_stays: [
    'What is marked as replaced can still be read.',
    'What is marked as replaced can’t be read any more. Look whether the bucket keeps versions, and whether the key may read them.',
  ],
  nothing_removed: [
    'The key of Openmind can remove nothing.',
    'The key of Openmind can remove files for good. Use the key of the user that the template made, and no other.',
  ],
  marked_goes_later: [
    'What is marked goes for good after 90 days, and nothing else does.',
    'The rules that clear the bucket are not as they should be. They have to delete what was replaced 90 days ago, then its marks, and nothing else.',
  ],
};

/** The two values of the key, as Amazon writes them: a line of titles, and one with both. */
function keyIn(world: World, path: string): readonly [id: string, key: string] {
  const bytes = world.read(path);
  const text = bytes === null ? '' : new TextDecoder().decode(bytes);
  const lines = text.replace(/^\uFEFF/u, '').split(/\r?\n/u);
  const last = lines.filter((line) => line.trim() !== '').at(-1) ?? '';
  const [id = '', key = '', ...more] = last.split(',').map((part) => part.trim());
  if (!/^[A-Z0-9]{16,128}$/u.test(id) || !/^[\w+/=]{30,}$/u.test(key) || more.length > 0) {
    throw new Stopped(
      `The file ${path} holds no access key. It is the file that Amazon offers as "Download .csv file" when you make the key: a line with titles, and one with the two values.`,
    );
  }
  return [id, key];
}

function settingsOf(world: World, options: LedgerOnOptions): Settings | null {
  const { bucket, region, key_file: path } = options;
  if (bucket === undefined && region === undefined && path === undefined) {
    return null;
  }
  if (bucket === undefined || region === undefined || path === undefined) {
    throw new Stopped(
      'ledger-on needs --bucket, --region and --key-file together. Without all three it only tries the rules again.',
    );
  }
  const [id, key] = keyIn(world, path);
  return { LEDGER_BUCKET: bucket, LEDGER_REGION: region, LEDGER_KEY_ID: id, LEDGER_KEY: key };
}

/** The copy opens only with the root secret. If Cloudflare is lost, the sheet has the only one. */
async function askForSheet(world: World, rootKey: string): Promise<void> {
  world.say(
    'Take out your recovery sheet. If Cloudflare is ever lost, this copy opens only with the root secret on it. Type or paste the root secret from the sheet. It stays on this computer, and is only compared:',
  );
  const typed = (await world.read_line()).trim();
  if (!isRootSecret(typed) || rootKeyName(typed) !== rootKey) {
    throw new Stopped(
      'This is not the root secret of this instance. Without the right one the copy would be of no use, so it was not turned on. Look for the right sheet. Nothing was changed.',
    );
  }
}

interface Before {
  readonly root_key: string;
  /** One without data is right too: after a loss, this is how it gets everything back. */
  readonly is_set_up: boolean;
  readonly to: LedgerTo | null;
}

async function before(door: Door): Promise<Before> {
  const state = await stateNow(door);
  if (state === null) {
    throw new Stopped('The instance does not answer. Nothing was changed.');
  }
  if (state.ledger === null) {
    throw new Stopped(TOO_OLD);
  }
  if (state.root_key === null) {
    throw new Stopped(
      'This instance has no root secret yet. Run npx openmind-host create first. Nothing was changed.',
    );
  }
  return { root_key: state.root_key, is_set_up: state.is_set_up === true, to: state.ledger_to };
}

/** The settings that were there before look just as right, so each has to be the new one. */
async function arrive(door: Door, settings: Settings): Promise<void> {
  const has = await door.wait(
    SECRETS_MS,
    ({ ledger_to: to }) =>
      to?.bucket === settings.LEDGER_BUCKET &&
      to.region === settings.LEDGER_REGION &&
      to.key_id === settings.LEDGER_KEY_ID,
  );
  if (!has.is_wanted) {
    throw new Stopped(
      'The settings are saved, but the instance does not use them yet. Run this command again in some minutes.',
    );
  }
  if (has.state?.ledger?.is_set !== 'on') {
    throw new Stopped(
      'The settings are saved, but they can’t be right, so nothing is sent. Look at the name of the bucket and the region, and run this command again.',
    );
  }
}

/** Answers whether changes are sent from now on. */
async function putIn(
  world: World,
  door: Door,
  ref: ReturnType<typeof workerRef>,
  settings: Settings,
): Promise<boolean> {
  const { root_key: rootKey, is_set_up: isSetUp, to } = await before(door);
  await askForSheet(world, rootKey);
  await putSecrets(world, ref, settings);
  const isSame = to?.bucket === settings.LEDGER_BUCKET && to.region === settings.LEDGER_REGION;
  // Another bucket has nothing of what the one before got. Before the set-up nothing was sent.
  const isOther = isSetUp && to !== null && !isSame;
  try {
    await arrive(door, settings);
    if (isOther) {
      await door.beginAnew();
    }
  } catch (fault) {
    if (isOther) {
      world.say(NEEDS_ALL);
    }
    throw fault;
  }
  return isSetUp;
}

async function tried(world: World, door: Door): Promise<readonly TriedRule[]> {
  for (let count = 1; ; count += 1) {
    const rules = await door.tryLedger();
    const takes = rules.find(({ rule }) => rule === 'takes_files');
    if (takes === undefined || takes.holds === 'yes' || count === TRIES) {
      return rules;
    }
    await world.wait(BETWEEN_MS);
  }
}

function sayRules(world: World, rules: readonly TriedRule[]): boolean {
  for (const { rule, holds } of rules) {
    const [good, bad] = RULES[rule] ?? [rule, rule];
    const unknown = `The other company gave no answer that tells this: ${good}`;
    const words = { yes: `  ok    ${good}`, no: `  WRONG ${bad}`, unknown: `  ?     ${unknown}` };
    world.say(words[holds]);
  }
  return rules.every(({ holds }) => holds === 'yes');
}

function sayNext(world: World, keyFile: string | undefined, isSetUp: boolean): void {
  world.say(`Delete the file ${keyFile ?? ''} now: nobody needs it any more.`);
  world.say(
    isSetUp
      ? 'From now on each change is copied there. Run npx openmind-host doctor in a quarter of an hour, to see that the first full copy is there.'
      : 'Nothing is sent before this instance has data. If it is to get everything back from there, run npx openmind-host rebuild now.',
  );
}

/** Turns the copy with another company on, or only tries its rules. */
export async function ledgerOn(world: World, options: LedgerOnOptions): Promise<number> {
  const settings = settingsOf(world, options);
  const ref = workerRef(options.name, await resolveAccount(world, options.account));
  const { hosted } = await openmindAt(world, ref);
  const place = { ...ref, address: addressFor(hosted), bucket: hosted.bucket };
  return await withDoor(world, place, async (door) => {
    const isSetUp = settings === null ? null : await putIn(world, door, ref, settings);
    world.say('Each rule of the bucket is tried:');
    const rules = await tried(world, door);
    if (rules.length === 0) {
      throw new Stopped(
        'This instance has no copy with another company yet. Give --bucket, --region and --key-file to turn it on.',
      );
    }
    if (!sayRules(world, rules)) {
      world.say(
        'The settings are in place, but don’t count on this copy until each line above says ok. Set the bucket right, and run npx openmind-host ledger-on again to try the rules once more.',
      );
      return 1;
    }
    world.say('All rules hold.');
    if (isSetUp !== null) {
      sayNext(world, options.key_file, isSetUp);
    }
    return 0;
  });
}
