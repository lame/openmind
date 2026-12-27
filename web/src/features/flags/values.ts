import type { Schemas } from '../../api/client.ts';
import { toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';

export type Flag = Schemas['FlagInfo'];
export type Serve = Schemas['Serve'];
export type Gradual = Extract<Serve, { type: 'gradual' }>;
export type Clause = Schemas['Clause'];
export type By = Schemas['By'];
export type Environment = Schemas['Environment'];
type Variation = Schemas['Variation'];
type Kind = Schemas['ValueKind'];

/** Before that it decides nothing. The first version is the one it is made with. */
export const wasSet = ({ version }: Schemas['SettingInfo']): boolean => version > 1;

const MINUTE = 60_000;
const WHOLE = 10_000;

/** What someone typed at one place of a list of fields with this name. */
const at = (typed: Typed, name: string, place: number): string =>
  (typed.all(name)[place] ?? '').trim();

/** `undefined` for what is no JSON. */
function parsed(text: string): unknown {
  try {
    return JSON.parse(text);
  } catch {
    return undefined;
  }
}

/** What a typed value means. `undefined` for what it can't be. */
export function valueOf(kind: Kind, text: string): unknown {
  switch (kind) {
    case 'switch':
      return text === 'true';
    case 'text':
      return text;
    case 'number': {
      const number = Number(text);
      return text === '' || !Number.isFinite(number) ? undefined : number;
    }
    case 'data':
      return parsed(text);
  }
}

/** For people to read. */
export const valueText = (value: unknown): string =>
  typeof value === 'string' ? value : JSON.stringify(value);

/** As it stands in its field. In JSON a text has its quotes, or it would come back as something else. */
export const fieldText = (kind: Kind, value: unknown): string =>
  kind === 'data' ? JSON.stringify(value) : valueText(value);

/** A browser gives back other line ends than it got. */
const inLines = (text: string): string => text.replace(/\r\n?/g, '\n');

/** Who changes only a name keeps the value `before`, to the last space. */
export const readVariations = (
  typed: Typed,
  kind: Kind,
  before: readonly Variation[] = [],
): Variation[] =>
  typed.all('variations.key').map((key, place) => {
    const text = inLines(typed.all('variations.value')[place] ?? '');
    const old = before.find((one) => one.key === key.trim());
    const isOld = old !== undefined && inLines(fieldText(kind, old.value)) === text;
    return {
      key: key.trim(),
      name: at(typed, 'variations.name', place),
      value: isOld ? old.value : valueOf(kind, kind === 'text' ? text : text.trim()),
    };
  });

/** JSON that nobody can read, or a number that is none. The server would only see it missing. */
export const misfitsIn = (typed: Typed, kind: Kind): string[] =>
  readVariations(typed, kind).some(({ value }) => value === undefined) ? ['variations.value'] : [];

const NUMBERS = new Set<Clause['is']>(['less', 'at_most', 'greater', 'at_least']);

/**
 * Nobody can see whether a site says `5` or `"5"`, or `true` or `"true"`. One of the values is
 * enough, so both are asked for.
 */
function meant(text: string): unknown[] {
  if (text === 'true' || text === 'false') {
    return [text, text === 'true'];
  }
  return Number.isFinite(Number(text)) ? [text, Number(text)] : [text];
}

function valuesOf(is: Clause['is'], text: string): unknown[] {
  const lines = text
    .split('\n')
    .map((line) => line.trim())
    .filter((line) => line !== '');
  if (NUMBERS.has(is)) {
    return lines.map(Number);
  }
  return is === 'one_of' ? lines.flatMap(meant) : lines;
}

/** Each one once, also where both ways of writing it are asked for. */
export const valuesText = (clause: Clause): string[] => [...new Set(clause.values.map(valueText))];

export const TESTS = [
  'one_of',
  'in_segment',
  'starts_with',
  'ends_with',
  'contains',
  'matches',
  'less',
  'at_most',
  'greater',
  'at_least',
  'before',
  'after',
  'version_is',
  'version_below',
  'version_above',
] as const satisfies readonly Clause['is'][];

export const readClauses = (typed: Typed): Clause[] =>
  typed.all('all.is').map((said, place) => {
    const is = TESTS.find((one) => one === said) ?? 'one_of';
    return {
      kind: at(typed, 'all.kind', place) || 'visitor',
      attribute: is === 'in_segment' ? '' : at(typed, 'all.attribute', place),
      is,
      values: valuesOf(is, typed.all('all.values')[place] ?? ''),
      not: at(typed, 'all.not', place) === 'yes',
    };
  });

/** Everyone who has the same there gets the same. */
export function readBy(typed: Typed, name = 'by'): By {
  const kind = typed.text(`${name}.kind`);
  return kind === 'other'
    ? { kind: typed.text(`${name}.other`), attribute: typed.maybe(`${name}.attribute`) }
    : { kind: kind || 'visitor', attribute: null };
}

export const isOther = ({ kind, attribute }: By): boolean =>
  (attribute ?? null) !== null || !['visitor', 'person'].includes(kind);

const UNITS = { minutes: 1, hours: 60, days: 60 * 24 } as const;
export type Unit = keyof typeof UNITS;
export const UNIT_NAMES = ['minutes', 'hours', 'days'] as const satisfies readonly Unit[];

/** The largest unit that needs no fraction. */
export function inUnit(minutes: number): readonly [number: number, unit: Unit] {
  const unit = (['days', 'hours'] as const).find((one) => minutes % UNITS[one] === 0) ?? 'minutes';
  return [minutes / UNITS[unit], unit];
}

type Steps = Gradual['steps'];
/** How most people do it. No step is above a half, so that a test can compare it. */
export const USUAL: Readonly<Record<'careful' | 'usual' | 'quick', Steps>> = {
  careful: [
    { share_bps: 100, minutes: UNITS.days },
    { share_bps: 1_000, minutes: 3 * UNITS.days },
    { share_bps: 5_000, minutes: 7 * UNITS.days },
  ],
  usual: [
    { share_bps: 1_000, minutes: UNITS.days },
    { share_bps: 5_000, minutes: 3 * UNITS.days },
  ],
  quick: [
    { share_bps: 1_000, minutes: UNITS.hours },
    { share_bps: 5_000, minutes: UNITS.hours },
  ],
};

const readSteps = (typed: Typed): Steps =>
  typed.all('steps.share').map((share, place) => {
    const unit = UNIT_NAMES.find((one) => one === at(typed, 'steps.unit', place)) ?? 'days';
    const minutes = Math.round(Number(at(typed, 'steps.long', place)) * UNITS[unit]);
    return { share_bps: toBps(share.trim()), minutes: minutes > 0 ? minutes : 0 };
  });

/**
 * What the fields of `ServeFields` say, for a change that is made at this `moment`. A gradual change
 * that begins as `before` goes on, or still stands still.
 */
export function readServe(typed: Typed, before: Serve | undefined, moment: string): Serve {
  switch (typed.text('serve.type')) {
    case 'split': {
      const shares = typed.all('shares.variation').map((variation, place) => ({
        variation,
        share_bps: toBps(at(typed, 'shares.share', place)),
      }));
      return {
        type: 'split',
        by: readBy(typed),
        shares: shares.filter(({ share_bps }) => share_bps > 0),
      };
    }
    case 'gradual': {
      const goesOn = typed.text('serve.begins') === 'same' && before?.type === 'gradual';
      return {
        type: 'gradual',
        by: readBy(typed),
        from: typed.text('serve.from'),
        to: typed.text('serve.to'),
        starts_at: goesOn ? before.starts_at : moment,
        steps: readSteps(typed),
        held_at: goesOn ? (before.held_at ?? null) : null,
      };
    }
    default:
      return { type: 'one', variation: typed.text('serve.variation') };
  }
}

export interface Progress {
  /** That have the new one now. */
  readonly share: number;
  readonly state: 'waits' | 'grows' | 'held' | 'over';
  readonly endsAt: string;
}

const timeOf = (moment: string): number => new Date(moment).getTime();

/** Where a gradual change stands. It follows from the clock alone, as on the server. */
export function progressOf({ starts_at, steps, held_at }: Gradual, now: Date): Progress {
  const isHeld = typeof held_at === 'string' && timeOf(held_at) <= now.getTime();
  const reached = isHeld ? timeOf(held_at) : now.getTime();
  let ends = timeOf(starts_at);
  const waits = reached < ends;
  let share: number | undefined = waits ? 0 : undefined;
  for (const step of steps) {
    ends += step.minutes * MINUTE;
    share ??= reached < ends ? step.share_bps : undefined;
  }
  const endsAt = new Date(ends).toISOString();
  if (share === undefined) {
    return { share: WHOLE, state: 'over', endsAt };
  }
  const grows = waits ? 'waits' : 'grows';
  return { share, state: isHeld ? 'held' : grows, endsAt };
}
