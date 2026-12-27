import type { Schemas } from '../../api/client.ts';
import { isDay } from '../../domain/days.ts';

export type Sum = Schemas['PaySum'];
export type Line = Schemas['OwedLine'];
export type Terms = Schemas['PayTerms'];

export const VIEWS = ['period', 'terms', 'own'] as const;
export type View = (typeof VIEWS)[number];

/** What of pay is on the screen. */
export interface PayPlace {
  readonly studio?: string | undefined;
  readonly view?: View | undefined;
  /** Any day of the pay period. */
  readonly day?: string | undefined;
  /** Whose statement is open. */
  readonly person?: string | undefined;
  /** One that was released, where the pay period had other days then. */
  readonly statement?: string | undefined;
}

/** Without what is not said, so that the address does not name it. */
export const tidy = (place: PayPlace): PayPlace =>
  Object.fromEntries(Object.entries(place).filter(([, value]) => value !== undefined));

export function readPayPlace(search: Record<string, unknown>): PayPlace {
  const text = (name: string): string | undefined => {
    const value = search[name];
    return typeof value === 'string' && value !== '' ? value : undefined;
  };
  const day = text('day');
  return tidy({
    studio: text('studio'),
    view: VIEWS.find((one) => one === search['view']),
    day: day !== undefined && isDay(day) ? day : undefined,
    person: text('person'),
    statement: text('statement'),
  });
}

/** What the parts of the page need to know. */
export interface Around {
  readonly studioId: string;
  readonly zone: string;
  /** May change what others are paid. */
  readonly edits: boolean;
  readonly go: (more: PayPlace) => void;
}
