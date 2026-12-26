import type { Schemas } from '../../api/client.ts';
import { isDay } from '../../domain/days.ts';

export type Card = Schemas['TimeCard'];
export type Week = Schemas['WeekInfo'];

export const VIEWS = ['card', 'team', 'pay'] as const;
export type View = (typeof VIEWS)[number];

/** Which hours are on the screen. */
export interface HoursPlace {
  readonly studio?: string | undefined;
  readonly view?: View | undefined;
  /** Any day of the week or of the pay period. */
  readonly day?: string | undefined;
  /** Whose card it is, where it is not the reader's own. */
  readonly person?: string | undefined;
}

/** Without what is not said, so that the address does not name it. */
export const tidy = (place: HoursPlace): HoursPlace =>
  Object.fromEntries(Object.entries(place).filter(([, value]) => value !== undefined));

export function readHoursPlace(search: Record<string, unknown>): HoursPlace {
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
  });
}

/** What the parts of the page need to know. */
export interface Around {
  readonly studioId: string;
  readonly zone: string;
  /** `null` for now. */
  readonly day: string | null;
  /** May approve, and write for others. */
  readonly leads: boolean;
  readonly go: (more: HoursPlace) => void;
}
