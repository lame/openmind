import type { DoorCall } from './door.ts';
import { isFields, isList, parseJson, type Fields, type Json } from './json.ts';
import { Stopped } from './stopped.ts';

const FOLDER = '/api/upkeep/';
/** It is tried in an empty database first, and a large one takes minutes. */
const RESTORE_MS = 900_000;
/** Some small files go there and back. */
const TRY_MS = 300_000;
/** All files of a week or more are read from the other company first. */
const REBUILD_MS = 3_600_000;

export type CanRestore = 'restore' | 'not_open' | 'needs_newer_release' | 'not_finished';

/** A backup in the bucket. */
export interface KeptBackup {
  readonly backup_id: string;
  readonly made_at: string;
  readonly can: CanRestore;
}

/** How many rows a table had then, and has now. */
export interface TableThen {
  readonly table: string;
  readonly rows_then: number;
  readonly rows_now: number | null;
}

export interface RestorePreview {
  readonly backup: KeptBackup;
  readonly tables: readonly TableThen[];
}

/** Messages and questions of one kind that a restore holds. */
export interface HeldKind {
  readonly kind: string;
  readonly count: number;
}

export type RestoreAnswer =
  | {
      readonly outcome: 'restored';
      readonly memberships_held: number;
      readonly knows_today: boolean;
    }
  | { readonly outcome: 'refused'; readonly why: string };

/** What came of making a backup from the copy with the other company. */
export type RebuildAnswer =
  | {
      readonly outcome: 'rebuilt';
      readonly backup_id: string;
      /** The end of the last change in it. */
      readonly shows_at: string;
      /** The copy begins anew here, before the moment that was asked for. */
      readonly begins_anew_at: string | null;
      /** Clients who were deleted after that moment. */
      readonly erased_since: number;
      /** Someone wrote another file under a name that was taken. */
      readonly has_doubles: boolean;
      /** Something newer lies there that does not open. */
      readonly is_passed_over: boolean;
    }
  | {
      readonly outcome: 'refused';
      readonly why: string;
      readonly file: string | null;
      readonly good_until: string | null;
    };

/** Whether one rule of the bucket at the other company holds. */
export interface TriedRule {
  readonly rule: string;
  readonly holds: 'yes' | 'no' | 'unknown';
}

export type HeldThen = 'send' | 'drop';

/** What the door does about backups that are there already. */
export interface RestoreDoor {
  /** Null when the release that runs is from before restores. */
  backups(): Promise<readonly KeptBackup[] | null>;
  preview(id: string): Promise<RestorePreview>;
  restore(id: string, withoutBackup: boolean, otherSideIsGone: boolean): Promise<RestoreAnswer>;
  letGo(then: HeldThen): Promise<void>;
  /** Makes a backup from the copy with the other company. Without a moment, of the newest state. */
  rebuild(at: string | null): Promise<RebuildAnswer>;
  /** False where there is no such copy. */
  beginAnew(): Promise<boolean>;
  /** Tries each rule of the bucket there. None where there is no such copy. */
  tryLedger(): Promise<readonly TriedRule[]>;
}

const CAN: readonly CanRestore[] = ['restore', 'not_open', 'needs_newer_release', 'not_finished'];

/** Every part must be as it should be, or nothing of the list counts. */
function listOf<T>(value: Json | undefined, read: (fields: Fields) => T | null): T[] | null {
  if (!isList(value)) {
    return null;
  }
  const found = value.map((one) => (isFields(one) ? read(one) : null));
  const whole = found.filter((one) => one !== null);
  return whole.length === found.length ? whole : null;
}

function keptOf(fields: Fields): KeptBackup | null {
  const { backup_id: id, made_at: madeAt } = fields;
  const can = CAN.find((one) => one === fields['can']);
  if (typeof id !== 'string' || typeof madeAt !== 'string' || can === undefined) {
    return null;
  }
  return { backup_id: id, made_at: madeAt, can };
}

function tableOf(fields: Fields): TableThen | null {
  const { table, rows_then: then, rows_now: now } = fields;
  if (typeof table !== 'string' || typeof then !== 'number') {
    return null;
  }
  return {
    table,
    rows_then: then,
    rows_now: typeof now === 'number' ? now : null,
  };
}

function kindOf(fields: Fields): HeldKind | null {
  const { kind, count } = fields;
  return typeof kind === 'string' && typeof count === 'number' ? { kind, count } : null;
}

/** Null when nothing is held. */
export function heldOf(value: Json | undefined): readonly HeldKind[] | null {
  return isFields(value) ? listOf(value['messages'], kindOf) : null;
}

function previewOf(body: Json): RestorePreview | null {
  if (!isFields(body) || !isFields(body['backup'])) {
    return null;
  }
  const backup = keptOf(body['backup']);
  const tables = listOf(body['tables'], tableOf);
  return backup === null || tables === null ? null : { backup, tables };
}

function answerOf(body: Json): RestoreAnswer | null {
  if (!isFields(body)) {
    return null;
  }
  const { outcome, why, memberships_held: held, knows_today: kept } = body;
  if (outcome === 'refused' && typeof why === 'string') {
    return { outcome, why };
  }
  if (outcome === 'restored' && typeof held === 'number' && typeof kept === 'boolean') {
    return { outcome, memberships_held: held, knows_today: kept };
  }
  return null;
}

const textOrNull = (value: Json | undefined): string | null =>
  typeof value === 'string' ? value : null;

function rebuiltOf(body: Json): RebuildAnswer | null {
  if (!isFields(body)) {
    return null;
  }
  const { outcome, why, backup_id: id, shows_at: showsAt, erased_since: erased } = body;
  if (outcome === 'refused' && typeof why === 'string') {
    const goodUntil = textOrNull(body['good_until']);
    return {
      outcome,
      why,
      file: textOrNull(body['file']),
      good_until: goodUntil,
    };
  }
  if (typeof id !== 'string' || typeof showsAt !== 'string' || typeof erased !== 'number') {
    return null;
  }
  return outcome === 'rebuilt'
    ? {
        outcome,
        backup_id: id,
        shows_at: showsAt,
        begins_anew_at: textOrNull(body['begins_anew_at']),
        erased_since: erased,
        has_doubles: body['has_doubles'] === true,
        is_passed_over: body['is_passed_over'] === true,
      }
    : null;
}

function ruleOf({ rule, holds }: Fields): TriedRule | null {
  const isKnown = holds === 'yes' || holds === 'no' || holds === 'unknown';
  return typeof rule === 'string' && isKnown ? { rule, holds } : null;
}

interface Asked {
  readonly method: 'GET' | 'POST';
  readonly path: string;
  readonly silence: string;
  readonly patience_ms?: number;
}

export const UNKNOWN_ANSWER =
  'The instance answered in a way this installer does not know. Use the newest installer: npx openmind-host@latest.';

function readable<T>(value: T | null): T {
  if (value === null) {
    throw new Stopped(UNKNOWN_ANSWER);
  }
  return value;
}

export const TOO_OLD =
  'The release that runs cannot do this yet. Run npx openmind-host upgrade first.';

/** Null when the release that runs does not know this address. */
async function ifKnown(call: DoorCall, what: Asked): Promise<Json> {
  const answer = await call.ask(`${FOLDER}${what.path}`, {
    method: what.method,
    ...(what.patience_ms === undefined ? {} : { patience_ms: what.patience_ms }),
  });
  if (answer === null) {
    throw new Stopped(what.silence);
  }
  if (answer.status === 404) {
    return null;
  }
  if (answer.status !== 200) {
    throw new Stopped(
      `The instance could not do this (it answered with status ${answer.status}). Nothing was changed. Run npx openmind-host doctor to see what is wrong.`,
    );
  }
  return readable(parseJson(answer.body) ?? null);
}

async function asked(call: DoorCall, what: Asked): Promise<Json> {
  const body = await ifKnown(call, what);
  if (body === null) {
    throw new Stopped(TOO_OLD);
  }
  return body;
}

const NO_ANSWER = 'The instance did not answer. Run npx openmind-host doctor to see what is wrong.';

function ledgerDoor(call: DoorCall): Pick<RestoreDoor, 'rebuild' | 'beginAnew' | 'tryLedger'> {
  return {
    rebuild: async (at) => {
      const moment = at === null ? '' : `?at=${encodeURIComponent(at)}`;
      const body = await asked(call, {
        method: 'POST',
        path: `ledger/rebuild${moment}`,
        silence:
          'The instance did not say how it ended. A large studio can take long, and nothing of today changes meanwhile. Look in half an hour with npx openmind-host restore whether a backup with that time is there.',
        patience_ms: REBUILD_MS,
      });
      return readable(rebuiltOf(body));
    },
    beginAnew: async () => {
      const body = await asked(call, {
        method: 'POST',
        path: 'ledger/anew',
        silence: NO_ANSWER,
      });
      return readable(isFields(body) ? body : null)['has_begun'] === true;
    },
    tryLedger: async () => {
      const body = await asked(call, {
        method: 'POST',
        path: 'ledger/try',
        silence: NO_ANSWER,
        patience_ms: TRY_MS,
      });
      return readable(isFields(body) ? listOf(body['rules'], ruleOf) : null);
    },
  };
}

export function restoreDoor(call: DoorCall): RestoreDoor {
  return {
    backups: async () => {
      const body = await ifKnown(call, {
        method: 'GET',
        path: 'backups',
        silence: NO_ANSWER,
      });
      return body === null ? null : readable(isFields(body) ? listOf(body['items'], keptOf) : null);
    },
    preview: async (id) => {
      const path = `restore?backup=${encodeURIComponent(id)}`;
      return readable(previewOf(await asked(call, { method: 'GET', path, silence: NO_ANSWER })));
    },
    restore: async (id, withoutBackup, otherSideIsGone) => {
      const consent = withoutBackup ? 'yes' : 'no';
      const gone = otherSideIsGone ? '&other_side=gone' : '';
      const body = await asked(call, {
        method: 'POST',
        path: `restore?backup=${encodeURIComponent(id)}&without_backup=${consent}${gone}`,
        silence:
          'The instance did not say how the restore ended. It may have gone through. Wait 15 minutes and run npx openmind-host held: if something is held, the backup is in place. Do not start it again before that.',
        patience_ms: RESTORE_MS,
      });
      return readable(answerOf(body));
    },
    letGo: async (then) => {
      await asked(call, {
        method: 'POST',
        path: `held?then=${then}`,
        silence: NO_ANSWER,
      });
    },
    ...ledgerDoor(call),
  };
}
