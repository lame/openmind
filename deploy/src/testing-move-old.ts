import type { Fields } from './json.ts';
import {
  bodyFields,
  jsonAnswer,
  maybeSilent,
  notFound,
  refusedWord,
  type OldFake,
  type OldMoveSetup,
  type OldStore,
} from './testing-move-shared.ts';
import { readTicket, rootKeyName, takeOf } from './ticket.ts';
import type { AskAnswer, AskRequest } from './world.ts';

interface TakeAsk {
  readonly take: string;
  readonly origin: string;
  readonly claim: string;
}

function takeProofOf(setup: OldMoveSetup): string {
  const ticket = readTicket(`openmind-move-1.${setup.secret}.${setup.origin}`);
  if (ticket === null) {
    throw new Error('The made-up old ticket is not a good ticket.');
  }
  return takeOf(ticket);
}

function takenAnswer(old: OldFake): AskAnswer {
  return jsonAnswer({ sealed_root: old.sealed, root_key_name: rootKeyName(old.root) });
}

function takeAskOf(body: Fields): TakeAsk | null {
  const take = body['take'];
  const origin = body['origin'];
  const claim = body['claim_hash'];
  if (typeof take !== 'string' || typeof origin !== 'string' || typeof claim !== 'string') {
    return null;
  }
  return { take, origin, claim };
}

function firstTake(state: OldStore, old: OldFake, asked: TakeAsk): AskAnswer {
  old.state = 'taken';
  old.taken_by = asked.origin;
  old.claim_hash = asked.claim;
  old.claim_used = false;
  state.takes += 1;
  return takenAnswer(old);
}

function secondTake(state: OldStore, old: OldFake, asked: TakeAsk): AskAnswer {
  if (old.claim_used) {
    return refusedWord('taken');
  }
  if (old.taken_by !== asked.origin) {
    return refusedWord('wrong_place');
  }
  old.claim_hash = asked.claim;
  state.takes += 1;
  return takenAnswer(old);
}

function takeOnOld(state: OldStore, old: OldFake, body: Fields): AskAnswer {
  const asked = takeAskOf(body);
  if (asked === null) {
    return notFound();
  }
  if (old.state === 'moved') {
    return refusedWord('moved');
  }
  if (asked.take !== old.take) {
    return notFound();
  }
  return old.state === 'open' ? firstTake(state, old, asked) : secondTake(state, old, asked);
}

export function handleOld(
  state: OldStore,
  address: string,
  request: AskRequest,
): AskAnswer | null | undefined {
  if (!address.endsWith('/api/move/take')) {
    return undefined;
  }
  const origin = address.slice(0, -'/api/move/take'.length);
  const old = state.olds.get(origin);
  if (old === undefined) {
    return undefined;
  }
  const body = bodyFields(request);
  const answer = body === null ? notFound() : takeOnOld(state, old, body);
  return maybeSilent(state, 'take', answer);
}

export function addOld(state: OldStore, setup: OldMoveSetup): void {
  state.olds.set(setup.origin, {
    origin: setup.origin,
    secret: setup.secret,
    root: setup.root,
    sealed: setup.sealed,
    take: takeProofOf(setup),
    state: 'open',
    taken_by: null,
    claim_hash: null,
    claim_used: false,
  });
}

export function setOldMoved(state: OldStore, value: boolean): void {
  for (const old of state.olds.values()) {
    old.state = value ? 'moved' : 'taken';
  }
}
