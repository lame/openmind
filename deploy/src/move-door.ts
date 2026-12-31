import type { DoorCall } from './door.ts';
import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import { UNKNOWN_ANSWER } from './restore-door.ts';
import { Stopped } from './stopped.ts';
import type { AskAnswer } from './world.ts';

const FOLDER = '/api/upkeep/move/';

export type MoveNewState = 'ready' | 'rehearsing' | 'rehearsed' | 'going' | 'copying' | 'arrived';

const STATES: readonly MoveNewState[] = [
  'ready',
  'rehearsing',
  'rehearsed',
  'going',
  'copying',
  'arrived',
];

/** How many rows a table had, when the move copied it. */
export interface MoveTable {
  readonly table: string;
  readonly rows: number;
  readonly sha256: string;
}

/** What a rehearsal found. */
export interface MoveReport {
  readonly tables: readonly MoveTable[];
  readonly files: number;
  readonly bytes: number;
  readonly backup_seconds: number;
  readonly trial_seconds: number;
  readonly settings_not_travelling: readonly string[];
  readonly passkey_only_people: number;
  readonly is_equal: boolean;
}

/** Where a move stands on the new instance. */
export interface MoveStanding {
  readonly from: string;
  readonly state: MoveNewState;
  readonly email_from: string | null;
  readonly is_email_confirmed: boolean;
  readonly report: MoveReport | null;
  readonly fault: string | null;
  readonly tries: number;
  readonly files: number;
  readonly bytes: number;
  readonly backup: string | null;
  readonly last_seen_at: string;
}

export interface MoveRefused {
  readonly kind: 'refused';
  readonly code: string;
  readonly reason: string | null;
}

export type MoveAnswer =
  | { readonly kind: 'standing'; readonly standing: MoveStanding | null }
  | MoveRefused
  | { readonly kind: 'silent' };

/** What the installer asks of the move door of the new instance. */
export interface MoveDoor {
  begin(asked: {
    readonly from: string;
    readonly address: string;
    readonly claim: string;
  }): Promise<MoveAnswer>;
  rehearse(emailFrom: string | null): Promise<MoveAnswer>;
  go(emailCode: string | null): Promise<MoveAnswer>;
  callOff(): Promise<MoveAnswer>;
  forget(): Promise<MoveAnswer>;
  /** Null when no move stands here. */
  standing(): Promise<MoveAnswer | null>;
}

function stringField(fields: Fields, key: string): string | null | undefined {
  const value = fields[key];
  if (value === null || typeof value === 'string') {
    return value;
  }
  return undefined;
}

function numberField(fields: Fields, key: string): number | undefined {
  const value = fields[key];
  return typeof value === 'number' ? value : undefined;
}

function boolField(fields: Fields, key: string): boolean | undefined {
  const value = fields[key];
  return typeof value === 'boolean' ? value : undefined;
}

function tableOf(value: Json): MoveTable | null {
  if (!isFields(value)) {
    return null;
  }
  const table = value['table'];
  const rows = value['rows'];
  const sha256 = value['sha256'];
  if (typeof table !== 'string' || typeof rows !== 'number' || typeof sha256 !== 'string') {
    return null;
  }
  return { table, rows, sha256 };
}

function tablesOf(value: Json | undefined): readonly MoveTable[] | null {
  if (!isList(value)) {
    return null;
  }
  const tables: MoveTable[] = [];
  for (const item of value) {
    const table = tableOf(item);
    if (table === null) {
      return null;
    }
    tables.push(table);
  }
  return tables;
}

function stringsOf(value: Json | undefined): readonly string[] | null {
  if (!isList(value)) {
    return null;
  }
  return value.every((one): one is string => typeof one === 'string') ? value : null;
}

interface ReportCounts {
  readonly files: number;
  readonly bytes: number;
  readonly backup_seconds: number;
  readonly trial_seconds: number;
  readonly passkey_only_people: number;
}

function countsOf(value: Fields): ReportCounts | null {
  const files = numberField(value, 'files');
  const bytes = numberField(value, 'bytes');
  const backupSeconds = numberField(value, 'backup_seconds');
  const trialSeconds = numberField(value, 'trial_seconds');
  const passkeys = numberField(value, 'passkey_only_people');
  if (files === undefined || bytes === undefined) {
    return null;
  }
  if (backupSeconds === undefined || trialSeconds === undefined) {
    return null;
  }
  if (passkeys === undefined) {
    return null;
  }
  return {
    files,
    bytes,
    backup_seconds: backupSeconds,
    trial_seconds: trialSeconds,
    passkey_only_people: passkeys,
  };
}

function reportOf(value: Json | undefined): MoveReport | null | undefined {
  if (value === undefined) {
    return undefined;
  }
  if (value === null) {
    return null;
  }
  if (!isFields(value)) {
    return undefined;
  }
  const tables = tablesOf(value['tables']);
  if (tables === null) {
    return undefined;
  }
  const settings = stringsOf(value['settings_not_travelling']);
  if (settings === null) {
    return undefined;
  }
  const counts = countsOf(value);
  if (counts === null) {
    return undefined;
  }
  const isEqual = boolField(value, 'is_equal');
  if (isEqual === undefined) {
    return undefined;
  }
  return { tables, ...counts, settings_not_travelling: settings, is_equal: isEqual };
}

function stateField(value: Json | undefined): MoveNewState | undefined {
  return STATES.find((one) => one === value);
}

interface StandingCore {
  readonly from: string;
  readonly state: MoveNewState;
  readonly is_email_confirmed: boolean;
  readonly last_seen_at: string;
}

function standingCoreOf(fields: Fields): StandingCore | null {
  const from = fields['from'];
  if (typeof from !== 'string') {
    return null;
  }
  const state = stateField(fields['state']);
  if (state === undefined) {
    return null;
  }
  const confirmed = boolField(fields, 'is_email_confirmed');
  if (confirmed === undefined) {
    return null;
  }
  const lastSeen = fields['last_seen_at'];
  if (typeof lastSeen !== 'string') {
    return null;
  }
  return { from, state, is_email_confirmed: confirmed, last_seen_at: lastSeen };
}

interface StandingStrings {
  readonly email_from: string | null;
  readonly fault: string | null;
  readonly backup: string | null;
}

function standingStringsOf(fields: Fields): StandingStrings | null {
  const emailFrom = stringField(fields, 'email_from');
  if (emailFrom === undefined) {
    return null;
  }
  const fault = stringField(fields, 'fault');
  if (fault === undefined) {
    return null;
  }
  const backup = stringField(fields, 'backup');
  if (backup === undefined) {
    return null;
  }
  return { email_from: emailFrom, fault, backup };
}

interface StandingNumbers {
  readonly tries: number;
  readonly files: number;
  readonly bytes: number;
}

function standingNumbersOf(fields: Fields): StandingNumbers | null {
  const tries = numberField(fields, 'tries');
  if (tries === undefined) {
    return null;
  }
  const files = numberField(fields, 'files');
  if (files === undefined) {
    return null;
  }
  const bytes = numberField(fields, 'bytes');
  if (bytes === undefined) {
    return null;
  }
  return { tries, files, bytes };
}

function standingOf(text: string): MoveStanding | null {
  const body = parseJson(text);
  if (!isFields(body)) {
    return null;
  }
  const core = standingCoreOf(body);
  if (core === null) {
    return null;
  }
  const strings = standingStringsOf(body);
  if (strings === null) {
    return null;
  }
  const numbers = standingNumbersOf(body);
  if (numbers === null) {
    return null;
  }
  const report = reportOf(body['report']);
  if (report === undefined) {
    return null;
  }
  return { ...core, ...strings, ...numbers, report };
}

export function problemOf(text: string): MoveRefused | null {
  const body = parseJson(text);
  if (!isFields(body)) {
    return null;
  }
  const code = body['code'];
  if (typeof code !== 'string') {
    return null;
  }
  const params = body['params'];
  const reason = isFields(params) && typeof params['reason'] === 'string' ? params['reason'] : null;
  return { kind: 'refused', code, reason };
}

function refusedOrUnknown(answer: AskAnswer): MoveAnswer {
  const refused = problemOf(answer.body);
  if (refused !== null) {
    return refused;
  }
  throw new Stopped(UNKNOWN_ANSWER);
}

function plainAnswer(answer: AskAnswer | null): MoveAnswer {
  if (answer === null || answer.status === 503) {
    return { kind: 'silent' };
  }
  if (answer.status === 200) {
    const standing = standingOf(answer.body);
    if (standing === null) {
      throw new Stopped(UNKNOWN_ANSWER);
    }
    return { kind: 'standing', standing };
  }
  return refusedOrUnknown(answer);
}

function forgetAnswer(answer: AskAnswer | null): MoveAnswer {
  if (answer === null || answer.status === 503) {
    return { kind: 'silent' };
  }
  if (answer.status === 200) {
    const body = parseJson(answer.body);
    if (isFields(body) && Object.keys(body).length === 0) {
      return { kind: 'standing', standing: null };
    }
    const standing = standingOf(answer.body);
    if (standing === null) {
      throw new Stopped(UNKNOWN_ANSWER);
    }
    return { kind: 'standing', standing };
  }
  return refusedOrUnknown(answer);
}

async function post(
  call: DoorCall,
  path: string,
  body: string | undefined,
): Promise<AskAnswer | null> {
  return await call.ask(`${FOLDER}${path}`, {
    method: 'POST',
    ...(body === undefined ? {} : { body }),
  });
}

export function moveDoor(call: DoorCall): MoveDoor {
  return {
    begin: async (asked) => {
      const body = JSON.stringify({ from: asked.from, address: asked.address, claim: asked.claim });
      return plainAnswer(await post(call, 'begin', body));
    },
    rehearse: async (emailFrom) => {
      const body = JSON.stringify({ email_from: emailFrom });
      return plainAnswer(await post(call, 'rehearse', body));
    },
    go: async (emailCode) => {
      const body = JSON.stringify({ email_code: emailCode });
      return plainAnswer(await post(call, 'go', body));
    },
    callOff: async () => plainAnswer(await post(call, 'call-off', undefined)),
    forget: async () => forgetAnswer(await post(call, 'forget', undefined)),
    standing: async () => {
      const answer = await call.ask(`${FOLDER}standing`, { method: 'GET' });
      if (answer === null || answer.status === 503) {
        return { kind: 'silent' };
      }
      if (answer.status === 404) {
        return null;
      }
      if (answer.status === 200) {
        const standing = standingOf(answer.body);
        if (standing === null) {
          throw new Stopped(UNKNOWN_ANSWER);
        }
        return { kind: 'standing', standing };
      }
      return refusedOrUnknown(answer);
    },
  };
}
