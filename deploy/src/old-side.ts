import { isFields, parseJson } from './json.ts';
import { problemOf, type MoveRefused } from './move-door.ts';
import { UNKNOWN_ANSWER } from './restore-door.ts';
import { Stopped } from './stopped.ts';
import { takeOf, type Ticket } from './ticket.ts';
import type { World } from './world.ts';

/** The ticket was taken, and the old instance sealed its root key for it. */
export interface TakeTaken {
  readonly kind: 'taken';
  readonly sealed_root: string;
  readonly root_key_name: string;
}

export type TakeAnswer = TakeTaken | MoveRefused | { readonly kind: 'silent' };

function takenOf(text: string): TakeTaken | null {
  const body = parseJson(text);
  if (!isFields(body)) {
    return null;
  }
  const sealed = body['sealed_root'];
  const name = body['root_key_name'];
  if (typeof sealed !== 'string' || typeof name !== 'string') {
    return null;
  }
  return { kind: 'taken', sealed_root: sealed, root_key_name: name };
}

/** Brings the ticket's proof, this new instance's address and the hash of its claim. */
export async function take(
  world: World,
  ticket: Ticket,
  asked: { readonly origin: string; readonly claim_hash: string },
): Promise<TakeAnswer> {
  const answer = await world.ask(`${ticket.from}/api/move/take`, {
    method: 'POST',
    body: JSON.stringify({
      take: takeOf(ticket),
      origin: asked.origin,
      claim_hash: asked.claim_hash,
    }),
  });
  if (answer === null || answer.status === 503) {
    return { kind: 'silent' };
  }
  if (answer.status === 200) {
    const taken = takenOf(answer.body);
    if (taken === null) {
      throw new Stopped(UNKNOWN_ANSWER);
    }
    return taken;
  }
  const refused = problemOf(answer.body);
  if (refused !== null) {
    return refused;
  }
  throw new Stopped(UNKNOWN_ANSWER);
}
