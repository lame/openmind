import { isFields, parseJson, type Fields } from './json.ts';
import type { MoveNewState, MoveReport } from './move-door.ts';
import type { AskAnswer, AskRequest } from './world.ts';

export type MoveWhat = 'take' | 'begin' | 'rehearse' | 'go' | 'standing' | 'call-off' | 'forget';

export interface OldMoveSetup {
  readonly origin: string;
  readonly secret: string;
  readonly root: string;
  readonly sealed: string;
}

export interface MoveReportSetup {
  readonly tables?: readonly {
    readonly table: string;
    readonly rows: number;
    readonly sha256: string;
  }[];
  readonly files?: number;
  readonly bytes?: number;
  readonly backup_seconds?: number;
  readonly trial_seconds?: number;
  readonly settings_not_travelling?: readonly string[];
  readonly passkey_only_people?: number;
  readonly is_equal?: boolean;
}

export interface MoveTarget {
  readonly name: string;
  readonly base: string;
  readonly rootSecret: string | undefined;
  readonly isSetUp: boolean;
  readonly setSetUp: (value: boolean) => void;
  readonly now: number;
}

export interface OldFake {
  readonly origin: string;
  readonly secret: string;
  readonly root: string;
  readonly sealed: string;
  readonly take: string;
  state: 'open' | 'taken' | 'moved';
  taken_by: string | null;
  claim_hash: string | null;
  claim_used: boolean;
}

export interface OldStore {
  readonly olds: Map<string, OldFake>;
  readonly silent: Map<MoveWhat, number>;
  takes: number;
}

export interface PendingState {
  readonly state: MoveNewState;
  readonly fault: string | null;
  readonly report: MoveReport | null | undefined;
}

export type Pending = PendingState | { readonly state: 'live' };

export interface FakeMove {
  readonly name: string;
  readonly from: string;
  readonly address: string;
  readonly claim_hash: string;
  state: MoveNewState;
  pending: Pending | null;
  email_from: string | null;
  email_code: string | null;
  is_email_confirmed: boolean;
  email_code_tries: number;
  report: MoveReport | null;
  fault: string | null;
  tries: number;
  files: number;
  bytes: number;
  backup: string | null;
}

export interface MoveFakeState {
  readonly olds: Map<string, OldFake>;
  readonly moves: Map<string, FakeMove>;
  readonly silent: Map<MoveWhat, number>;
  rehearsal_fault: string | null;
  going_fault: string | null;
  report: MoveReportSetup;
  email_code: string;
  begins: number;
  takes: number;
}

export function problemAnswer(code: string, status: number, reason?: string): AskAnswer {
  const params = reason === undefined ? {} : { reason };
  return {
    status,
    body: JSON.stringify({ code, status, params, reference: 'ref_test_made_up' }),
  };
}

export function notFound(): AskAnswer {
  return problemAnswer('not_found', 404);
}

export function refusedWord(reason: string): AskAnswer {
  return problemAnswer('wrong_moment', 422, reason);
}

export function jsonAnswer(value: object): AskAnswer {
  return { status: 200, body: JSON.stringify(value) };
}

export function bodyFields(request: AskRequest): Fields | null {
  if (request.body === undefined) {
    return null;
  }
  const parsed = parseJson(request.body);
  return isFields(parsed) ? parsed : null;
}

export function maybeSilent(
  state: { readonly silent: Map<MoveWhat, number> },
  what: MoveWhat,
  answer: AskAnswer | null,
): AskAnswer | null {
  const left = state.silent.get(what) ?? 0;
  if (left <= 0) {
    return answer;
  }
  if (left === 1) {
    state.silent.delete(what);
  } else {
    state.silent.set(what, left - 1);
  }
  return null;
}

export function makeReport(setup: MoveReportSetup): MoveReport {
  return {
    tables: setup.tables ?? [{ table: 'people', rows: 118, sha256: '0'.repeat(64) }],
    files: setup.files ?? 3,
    bytes: setup.bytes ?? 45,
    backup_seconds: setup.backup_seconds ?? 2,
    trial_seconds: setup.trial_seconds ?? 4,
    settings_not_travelling: setup.settings_not_travelling ?? ['EMAIL_FROM'],
    passkey_only_people: setup.passkey_only_people ?? 1,
    is_equal: setup.is_equal ?? true,
  };
}
