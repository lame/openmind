import type { Schemas } from '../../api/client.ts';
import { amountOf } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import type { Terms } from './place.ts';

export type Kind = Terms['type'];

export const KINDS: readonly Kind[] = [
  'per_session',
  'per_person',
  'per_taught_hour',
  'share',
  'hourly',
  'salary',
  'not_paid_here',
];

/** Only what is paid for teaching can be for one service. */
export const isForTeaching = (kind: Kind): boolean =>
  !['hourly', 'salary', 'not_paid_here'].includes(kind);

interface Fields {
  /** They have to be filled. */
  readonly needs: readonly string[];
  /** Amounts that may stay empty. */
  readonly may?: readonly string[];
  readonly percents?: readonly string[];
}

const FIELDS: Readonly<Record<Kind, Fields>> = {
  per_session: { needs: ['base'], may: ['extra'] },
  per_person: { needs: ['each'], may: ['least', 'most'] },
  per_taught_hour: { needs: ['rate'] },
  share: { needs: ['member_visit'], may: ['costs', 'least'], percents: ['share', 'fees'] },
  hourly: { needs: ['rate'] },
  salary: { needs: ['yearly'] },
  not_paid_here: { needs: [] },
};

export const needsOf = (kind: Kind): readonly string[] => [
  'from',
  ...FIELDS[kind].needs,
  ...(kind === 'share' ? ['share'] : []),
];

const isPercent = (text: string): boolean =>
  /^\d{1,3}([.,]\d{1,2})?$/.test(text) && Number(text.replace(',', '.')) <= 100;

/** A bonus needs both of its fields. One alone would be lost without a word. */
const halfBonus = (typed: Typed): readonly string[] => {
  const [above, extra] = [typed.text('above'), typed.text('extra')];
  if (above === '') {
    return extra === '' ? [] : ['above'];
  }
  return [...(/^\d{1,4}$/.test(above) ? [] : ['above']), ...(extra === '' ? ['extra'] : [])];
};

/** The filled fields that hold no amount or percentage. */
export function misfitsOf(kind: Kind, typed: Typed, currency: string): readonly string[] {
  const { needs, may = [], percents = [] } = FIELDS[kind];
  const isFilled = (name: string): boolean => typed.text(name) !== '';
  return [
    ...[...needs, ...may].filter(
      (name) => isFilled(name) && amountOf(typed.text(name), currency) === null,
    ),
    ...percents.filter((name) => isFilled(name) && !isPercent(typed.text(name))),
    ...(kind === 'per_session' ? halfBonus(typed) : []),
  ];
}

const bps = (text: string): number => Math.round(Number(text.replace(',', '.')) * 100);

const maybeAmount = (typed: Typed, name: string, currency: string): number | null =>
  typed.text(name) === '' ? null : amountOf(typed.text(name), currency);

function bonusOf(typed: Typed, currency: string): Schemas['Bonus'] | null {
  const each = maybeAmount(typed, 'extra', currency);
  return each === null ? null : { above: typed.number('above'), each };
}

/** What was typed, once nothing in it is missing or wrong. */
export function termsOf(kind: Kind, typed: Typed, currency: string): Terms {
  const amount = (name: string): number => amountOf(typed.text(name), currency) ?? 0;
  const who = typed.text('who') === 'had_a_place' ? 'had_a_place' : 'came';
  switch (kind) {
    case 'per_session':
      return { type: kind, base: amount('base'), bonus: bonusOf(typed, currency), who };
    case 'per_person':
      return {
        type: kind,
        each: amount('each'),
        least: amount('least'),
        most: maybeAmount(typed, 'most', currency),
        who,
      };
    case 'per_taught_hour':
      return { type: kind, rate: amount('rate'), who };
    case 'share':
      return {
        type: kind,
        share: bps(typed.text('share')),
        fees: bps(typed.text('fees')),
        costs: amount('costs'),
        member_visit: amount('member_visit'),
        least: amount('least'),
      };
    case 'hourly':
      return { type: kind, rate: amount('rate') };
    case 'salary':
      return { type: kind, yearly: amount('yearly') };
    case 'not_paid_here':
      return { type: kind };
  }
}
