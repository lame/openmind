import type { MoveNewState, MoveStanding } from './move-door.ts';
import {
  bodyFields,
  jsonAnswer,
  makeReport,
  maybeSilent,
  notFound,
  problemAnswer,
  refusedWord,
  type FakeMove,
  type MoveFakeState,
  type MoveTarget,
  type OldFake,
  type Pending,
} from './testing-move-shared.ts';
import { claimHash, rootKeyName } from './ticket.ts';
import type { AskAnswer, AskRequest } from './world.ts';

function standingJson(move: FakeMove, target: MoveTarget): MoveStanding {
  return {
    from: move.from,
    state: move.state,
    email_from: move.email_from,
    is_email_confirmed: move.is_email_confirmed,
    report: move.report,
    fault: move.fault,
    tries: move.tries,
    files: move.files,
    bytes: move.bytes,
    backup: move.backup,
    last_seen_at: new Date(target.now).toISOString(),
  };
}

function newMove(name: string, from: string, address: string, hash: string): FakeMove {
  return {
    name,
    from,
    address,
    claim_hash: hash,
    state: 'ready',
    pending: null,
    email_from: null,
    email_code: null,
    is_email_confirmed: false,
    email_code_tries: 0,
    report: null,
    fault: null,
    tries: 0,
    files: 0,
    bytes: 0,
    backup: null,
  };
}

function applyPending(
  state: MoveFakeState,
  move: FakeMove,
  pending: Pending,
  target: MoveTarget,
): boolean {
  if (pending.state === 'live') {
    target.setSetUp(true);
    const old = state.olds.get(move.from);
    if (old !== undefined) {
      old.state = 'moved';
    }
    state.moves.delete(move.name);
    return false;
  }
  move.state = pending.state;
  move.fault = pending.fault;
  if (pending.report !== undefined) {
    move.report = pending.report;
  }
  move.tries = pending.fault === null ? 0 : move.tries + 1;
  return true;
}

function nextPending(state: MoveFakeState, move: FakeMove): Pending | null {
  if (move.state === 'rehearsing') {
    if (state.rehearsal_fault !== null) {
      const fault = state.rehearsal_fault;
      state.rehearsal_fault = null;
      return { state: 'ready', fault, report: null };
    }
    return { state: 'rehearsed', fault: null, report: makeReport(state.report) };
  }
  if (move.state === 'going') {
    if (state.going_fault !== null) {
      const fault = state.going_fault;
      state.going_fault = null;
      return {
        state: 'rehearsed',
        fault,
        report: move.report ?? makeReport(state.report),
      };
    }
    return { state: 'copying', fault: null, report: undefined };
  }
  if (move.state === 'copying') {
    return { state: 'arrived', fault: null, report: undefined };
  }
  if (move.state === 'arrived') {
    return { state: 'live' };
  }
  return null;
}

function standingAnswer(state: MoveFakeState, target: MoveTarget, move: FakeMove): AskAnswer {
  if (move.pending !== null) {
    const pending = move.pending;
    move.pending = null;
    if (!applyPending(state, move, pending, target)) {
      return notFound();
    }
  }
  const answer = jsonAnswer(standingJson(move, target));
  move.pending = nextPending(state, move);
  return answer;
}

interface BeginAsk {
  readonly from: string;
  readonly address: string;
  readonly claim: string;
}

function beginAskOf(request: AskRequest): BeginAsk | null {
  const body = bodyFields(request);
  if (body === null) {
    return null;
  }
  const from = body['from'];
  const address = body['address'];
  const claim = body['claim'];
  if (typeof from !== 'string' || typeof address !== 'string' || typeof claim !== 'string') {
    return null;
  }
  return { from, address, claim };
}

function existingBegin(
  state: MoveFakeState,
  target: MoveTarget,
  asked: BeginAsk,
): AskAnswer | null {
  const existing = state.moves.get(target.name);
  if (existing === undefined) {
    return null;
  }
  if (
    existing.from === asked.from &&
    existing.address === asked.address &&
    existing.claim_hash === claimHash(asked.claim)
  ) {
    return jsonAnswer(standingJson(existing, target));
  }
  return refusedWord('already_moving');
}

function rootMatches(target: MoveTarget, old: OldFake): boolean {
  const own = target.rootSecret === undefined ? null : rootKeyName(target.rootSecret);
  return own !== null && own === rootKeyName(old.root);
}

function beginProblem(target: MoveTarget, old: OldFake, asked: BeginAsk): AskAnswer | null {
  if (target.isSetUp) {
    return refusedWord('not_empty');
  }
  if (asked.address !== target.base) {
    return refusedWord('wrong_address');
  }
  if (old.claim_used || old.claim_hash !== claimHash(asked.claim)) {
    return refusedWord('not_taken');
  }
  return rootMatches(target, old) ? null : refusedWord('wrong_root_key');
}

function beginOn(state: MoveFakeState, request: AskRequest, target: MoveTarget): AskAnswer {
  const asked = beginAskOf(request);
  if (asked === null) {
    return notFound();
  }
  const existing = existingBegin(state, target, asked);
  if (existing !== null) {
    return existing;
  }
  const old = state.olds.get(asked.from);
  if (old === undefined) {
    return refusedWord('not_taken');
  }
  const problem = beginProblem(target, old, asked);
  if (problem !== null) {
    return problem;
  }
  const move = newMove(target.name, asked.from, asked.address, claimHash(asked.claim));
  state.moves.set(target.name, move);
  old.claim_used = true;
  state.begins += 1;
  return jsonAnswer(standingJson(move, target));
}

function isEmail(text: string): boolean {
  return /^[^\s@]+@[^\s@]+\.[^\s@]+$/u.test(text);
}

function rehearseOn(state: MoveFakeState, target: MoveTarget, request: AskRequest): AskAnswer {
  const move = state.moves.get(target.name);
  if (move === undefined) {
    return notFound();
  }
  if (move.state !== 'ready' && move.state !== 'rehearsed') {
    return refusedWord('over');
  }
  const body = bodyFields(request);
  if (body === null) {
    return notFound();
  }
  const email = body['email_from'];
  if (email !== null && typeof email !== 'string') {
    return notFound();
  }
  if (typeof email === 'string' && !isEmail(email)) {
    return refusedWord('wrong_email');
  }
  move.state = 'rehearsing';
  move.pending = null;
  move.email_from = email;
  move.email_code = email === null ? null : state.email_code;
  move.is_email_confirmed = false;
  move.email_code_tries = 0;
  move.report = null;
  move.fault = null;
  move.tries = 0;
  move.files = 0;
  move.bytes = 0;
  move.backup = null;
  return jsonAnswer(standingJson(move, target));
}

function goAskOf(request: AskRequest): { readonly code: string | null } | null {
  const body = bodyFields(request);
  if (body === null) {
    return null;
  }
  const code = body['email_code'];
  if (code !== null && typeof code !== 'string') {
    return null;
  }
  return { code };
}

function confirmEmail(move: FakeMove, code: string | null): AskAnswer | null {
  if (move.email_from === null) {
    return null;
  }
  if (move.email_code_tries >= 5) {
    return problemAnswer('code_over', 422);
  }
  if (typeof code !== 'string' || code !== move.email_code) {
    if (typeof code === 'string') {
      move.email_code_tries += 1;
    }
    return problemAnswer('wrong_code', 422);
  }
  move.is_email_confirmed = true;
  return null;
}

function goOn(state: MoveFakeState, target: MoveTarget, request: AskRequest): AskAnswer {
  const move = state.moves.get(target.name);
  if (move === undefined) {
    return notFound();
  }
  if (move.state !== 'rehearsed') {
    return refusedWord('over');
  }
  if (move.report?.is_equal !== true) {
    return refusedWord('not_there');
  }
  const asked = goAskOf(request);
  if (asked === null) {
    return notFound();
  }
  const problem = confirmEmail(move, asked.code);
  if (problem !== null) {
    return problem;
  }
  move.state = 'going';
  move.fault = null;
  move.tries = 0;
  move.pending = null;
  return jsonAnswer(standingJson(move, target));
}

function callOffOn(state: MoveFakeState, target: MoveTarget): AskAnswer {
  const move = state.moves.get(target.name);
  if (move === undefined) {
    return notFound();
  }
  if (move.state === 'ready' || move.state === 'rehearsed') {
    return refusedWord('not_there');
  }
  if (move.state === 'arrived') {
    const old = state.olds.get(move.from);
    if (old?.state === 'moved') {
      return refusedWord('gave_over');
    }
  }
  move.pending = null;
  if (move.state === 'rehearsing') {
    move.state = 'ready';
    move.report = null;
  } else {
    move.state = 'rehearsed';
  }
  move.fault = 'called_off';
  move.tries += 1;
  return jsonAnswer(standingJson(move, target));
}

function forgetOn(state: MoveFakeState, target: MoveTarget): AskAnswer {
  const move = state.moves.get(target.name);
  if (move === undefined) {
    return notFound();
  }
  if (move.state !== 'ready' && move.state !== 'rehearsed') {
    return refusedWord('over');
  }
  state.moves.delete(move.name);
  return jsonAnswer({});
}

export function handleNew(
  state: MoveFakeState,
  action: string,
  request: AskRequest,
  target: MoveTarget,
): AskAnswer | null {
  if (action === 'begin') {
    return maybeSilent(state, 'begin', beginOn(state, request, target));
  }
  if (action === 'rehearse') {
    return maybeSilent(state, 'rehearse', rehearseOn(state, target, request));
  }
  if (action === 'go') {
    return maybeSilent(state, 'go', goOn(state, target, request));
  }
  if (action === 'call-off') {
    return maybeSilent(state, 'call-off', callOffOn(state, target));
  }
  if (action === 'forget') {
    return maybeSilent(state, 'forget', forgetOn(state, target));
  }
  if (action === 'standing') {
    const move = state.moves.get(target.name);
    const answer = move === undefined ? notFound() : standingAnswer(state, target, move);
    return maybeSilent(state, 'standing', answer);
  }
  return notFound();
}

export function placeMove(state: MoveFakeState, name: string, next: MoveNewState): void {
  const existing = state.moves.get(name);
  const from = [...state.olds.keys()][0] ?? 'https://old.example.com';
  const move = existing ?? newMove(name, from, '', '');
  move.state = next;
  move.pending = null;
  const hasReport =
    next === 'rehearsed' || next === 'going' || next === 'copying' || next === 'arrived';
  move.report = hasReport ? makeReport(state.report) : null;
  move.fault = null;
  move.email_from = null;
  move.email_code = null;
  move.is_email_confirmed = true;
  state.moves.set(name, move);
}
