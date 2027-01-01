import {
  currentWorker,
  ensureBucket,
  putSecrets,
  resolveAccount,
  type WorkerRef,
} from '../cloudflare.ts';
import { withDoor, type Door } from '../door.ts';
import type { MoveRefused } from '../move-door.ts';
import { moveSentence } from '../move-words.ts';
import { take } from '../old-side.ts';
import { releaseFile } from '../release-source.ts';
import { httpBase } from '../settings.ts';
import { Stopped } from '../stopped.ts';
import { claimHash, newClaim, openRoot, readTicket, rootKeyName, type Ticket } from '../ticket.ts';
import type { World } from '../world.ts';
import { addressFor, notOpenmind, openmindAt, workerRef } from './common.ts';
import {
  bucketOf,
  checkDomain,
  checkNear,
  checkState,
  FIRST_ANSWER_MS,
  installed,
  NEVER_THE_OLD_ONE,
  notYet,
  type InstallContext,
  type Installed,
  printRecoverySheet,
  repaired,
} from './install.ts';
import { refusalText, runFollow } from './move-follow.ts';

const ROOT_WAIT_MS = 120_000;
const BEGIN_TRIES = 5;
const BEGIN_GAP_MS = 3_000;
const TICKET_TRIES = 3;

/** Options of move-in. */
export interface MoveInOptions {
  readonly name: string;
  readonly account: string | undefined;
  readonly domain: string | undefined;
  readonly take_address: boolean;
  readonly near: string | undefined;
  readonly release: string | undefined;
  readonly trust: readonly string[];
  readonly call_off: boolean;
  readonly forget: boolean;
}

interface RootPlace {
  readonly world: World;
  readonly ref: WorkerRef;
  readonly door: Door;
  readonly ticket: Ticket;
  readonly address: string;
  readonly ownBase: string;
}

function takeRefusal(answer: MoveRefused): Stopped {
  if (answer.code === 'not_found') {
    return new Stopped(
      'There is no such ticket. It was used, ended, or replaced by a newer one. Make a new ticket in the app of the old instance, then run this command again.',
    );
  }
  if (answer.reason === 'wrong_place') {
    return new Stopped(
      'Someone at another address used this ticket first. Whoever did has the root key. In the app of the old instance, end the move, and do not go on.',
    );
  }
  if (answer.reason === 'taken') {
    return new Stopped(
      'This ticket was already used. If you used it yourself, such as in an earlier try, make a new ticket. If not, someone else has the root key: end the move in the app of the old instance and do not go on.',
    );
  }
  if (answer.reason === 'over') {
    return new Stopped('The ticket is too old. Make a new ticket in the app of the old instance.');
  }
  if (answer.reason === 'moved') {
    return new Stopped('That studio has moved already.');
  }
  return new Stopped(
    `The old instance refused the ticket: ${answer.code}${answer.reason === null ? '' : ` (${answer.reason})`}.`,
  );
}

function beginRefusal(answer: MoveRefused): Stopped {
  if (answer.reason === 'already_moving') {
    return new Stopped(
      'Another move has already begun here. Run npx openmind-host move-in --forget first, then try again.',
    );
  }
  if (answer.reason === 'not_empty') {
    return new Stopped('A studio is here already. Choose another name with --name <worker>.');
  }
  const word = answer.reason ?? answer.code;
  return new Stopped(moveSentence(word) ?? `The instance refused to begin the move: ${word}.`);
}

async function askTicket(world: World, ownBase: string): Promise<Ticket> {
  world.say(
    'A move ticket comes from the owner of the old instance. In its app, open Settings, then Move to another host.',
  );
  world.say('A ticket is worth as much as the root secret. Never show it or write it down.');
  for (let tries = 0; tries < TICKET_TRIES; tries += 1) {
    world.say('Paste the move ticket here:');
    const ticket = readTicket(await world.read_line());
    if (ticket === null) {
      world.say('That is not a move ticket. Copy it again from Settings, Move to another host.');
      continue;
    }
    if (ticket.from === ownBase) {
      throw new Stopped(
        'That ticket is for this instance itself. Make the ticket in the app of the old instance.',
      );
    }
    return ticket;
  }
  throw new Stopped(
    'No move ticket was given after 3 tries. Run npx openmind-host move-in again when you have it.',
  );
}

async function beginMove(
  world: World,
  door: Door,
  asked: { readonly from: string; readonly address: string; readonly claim: string },
): Promise<void> {
  for (let tries = 0; tries < BEGIN_TRIES; tries += 1) {
    if (tries > 0) {
      await world.wait(BEGIN_GAP_MS);
    }
    const answer = await door.begin(asked);
    if (answer.kind === 'silent') {
      continue;
    }
    if (answer.kind === 'refused') {
      throw beginRefusal(answer);
    }
    return;
  }
  throw new Stopped(
    'The new instance did not answer to begin the move. Run the same command again with the same ticket.',
  );
}

async function takeRoot(place: RootPlace): Promise<void> {
  const { world, ticket, ownBase } = place;
  const claim = newClaim(world);
  const answer = await take(world, ticket, { origin: ownBase, claim_hash: claimHash(claim) });
  if (answer.kind === 'silent') {
    throw new Stopped(
      'The old instance did not answer when asked for the ticket. Run the same command again with the same ticket.',
    );
  }
  if (answer.kind === 'refused') {
    throw takeRefusal(answer);
  }
  const root = openRoot(ticket, answer.sealed_root);
  if (root === null) {
    throw new Stopped(
      'The sealed root key did not open with this ticket. Run the same command again with the same ticket.',
    );
  }
  const name = rootKeyName(root);
  if (name !== answer.root_key_name) {
    throw new Stopped(
      'The old instance gave a root key that is not the one it named. Nothing was put in place. Ask for a new ticket.',
    );
  }
  printRecoverySheet(world, place.address, root, [
    `This is the same root secret as before the move. It now belongs to ${httpBase(place.address)}.`,
  ]);
  await putSecrets(world, place.ref, { ROOT_SECRET: root });
  const waited = await place.door.wait(ROOT_WAIT_MS, (state) => state.root_key === name);
  if (!waited.is_wanted) {
    throw new Stopped(
      'The root key did not appear in the new instance in time. Run the same command again with the same ticket.',
    );
  }
  await beginMove(world, place.door, { from: ticket.from, address: ownBase, claim });
}

async function afterInstall(
  world: World,
  ctx: InstallContext,
  door: Door,
  done: Installed,
): Promise<number> {
  const address = done.hosted.address;
  const ownBase = httpBase(address);
  const { state } = await door.wait(FIRST_ANSWER_MS, () => true);
  if (state === null) {
    throw new Stopped(notYet(address, 'move-in'));
  }
  checkState(state);
  if (state.moving?.side === 'new') {
    return await runFollow(world, door, address);
  }
  if (state.moving?.side === 'old') {
    throw new Stopped(
      'This instance is the old side of a move, the side that a studio moves away from. Choose another --name for the new instance.',
    );
  }
  if (state.is_set_up === true) {
    throw new Stopped(
      'A studio is here already. If it is the one that was moved, the move is finished. Otherwise choose another name with --name <worker>.',
    );
  }
  const backups = (await door.backups()) ?? [];
  if (backups.length > 0) {
    throw new Stopped(
      `The bucket ${done.hosted.bucket} holds backups of an earlier Openmind. This instance must be empty for a move. Choose another name with --name <worker>.`,
    );
  }
  const ticket = await askTicket(world, ownBase);
  await takeRoot({ world, ref: ctx.ref, door, ticket, address, ownBase });
  return await runFollow(world, door, address);
}

async function doCallOff(world: World, door: Door): Promise<number> {
  const answer = await door.callOff();
  if (answer.kind === 'silent') {
    throw new Stopped('The instance did not answer. Try again in a minute.');
  }
  if (answer.kind === 'standing') {
    world.say('The move is called off. The old studio goes on working as before.');
    return 0;
  }
  if (answer.code === 'not_found') {
    world.say('There is no move here to call off.');
    return 0;
  }
  if (answer.reason === 'not_there') {
    world.say(
      'Nothing is running here, so there is nothing to call off. The old studio goes on working as before.',
    );
    return 0;
  }
  if (answer.reason === 'gave_over') {
    throw new Stopped('It is too late to call the move off. The move finishes by itself.');
  }
  throw new Stopped(refusalText(answer));
}

async function doForget(world: World, door: Door): Promise<number> {
  const answer = await door.forget();
  if (answer.kind === 'silent') {
    throw new Stopped('The instance did not answer. Try again in a minute.');
  }
  if (answer.kind === 'standing') {
    world.say('The move is forgotten. A new ticket can be used now.');
    return 0;
  }
  if (answer.code === 'not_found') {
    world.say('There is no move here to forget.');
    return 0;
  }
  if (answer.reason === 'over') {
    throw new Stopped('A move is under way here. Run npx openmind-host move-in --call-off first.');
  }
  throw new Stopped(refusalText(answer));
}

async function onlyMove(world: World, options: MoveInOptions): Promise<number> {
  const ref = workerRef(options.name, await resolveAccount(world, options.account));
  const { hosted } = await openmindAt(world, ref);
  const place = { ...ref, address: addressFor(hosted), bucket: hosted.bucket };
  return await withDoor(world, place, async (door) => {
    if (options.forget) {
      return await doForget(world, door);
    }
    return await doCallOff(world, door);
  });
}

/** Moves a studio here from another Openmind, or calls the move off or forgets it. */
export async function moveIn(world: World, options: MoveInOptions): Promise<number> {
  if (options.call_off || options.forget) {
    return await onlyMove(world, options);
  }
  const given =
    options.release === undefined ? null : releaseFile(world, options.release, options.trust);
  const account = await resolveAccount(world, options.account);
  const ref = workerRef(options.name, account);
  const ctx: InstallContext = {
    world,
    ref,
    options: {
      name: options.name,
      account: options.account,
      domain: options.domain,
      take_address: options.take_address,
      near: options.near,
      release: options.release,
      trust: options.trust,
    },
    given,
    root: null,
  };
  const now = await currentWorker(world, ref);
  if (now.kind === 'foreign') {
    throw notOpenmind(ref.name);
  }
  checkNear(ctx, now);
  await checkDomain(ctx, now, NEVER_THE_OLD_ONE);
  const bucket = bucketOf(ctx, now);
  await ensureBucket(world, ref, bucket);
  const first = await installed(ctx, now);
  const place = { ...ref, address: first.hosted.address, bucket };
  return await withDoor(world, place, async (door) => {
    const done = await repaired(ctx, door, now, first);
    return await afterInstall(world, ctx, door, done);
  });
}
