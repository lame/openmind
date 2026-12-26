import type { ReadInput } from '../../api/client.ts';
import { isDay, later } from '../../domain/days.ts';
import { firstDay, lastDay, monthAfter, monthOf } from '../../domain/months.ts';

export const VIEWS = ['attendance', 'stay', 'instructors'] as const;
export type View = (typeof VIEWS)[number];

export const PERIODS = ['30', '90', '365', 'month', 'last-month', 'own'] as const;
export type Period = (typeof PERIODS)[number];

/** Whoever is behind a number can be listed. */
export type Behind = ReadInput<'/api/v1/reports/people'>[0]['number'];
export const BEHIND = [
  'visits',
  'class_visits',
  'private_visits',
  'no_shows',
  'late_cancels',
  'new_clients',
  'came_back',
  'did_not_come_back',
  'still_open',
  'members_joined',
  'members_left',
  'pass_ended',
] as const satisfies readonly Behind[];

/** Which report is on the screen. The address holds it, so it can be kept and sent to others. */
export interface ReportsPlace {
  /** None for all that the reader may see. */
  readonly studio?: string | undefined;
  readonly view?: View | undefined;
  readonly period?: Period | undefined;
  /** Only for days of one's own. */
  readonly from?: string | undefined;
  readonly until?: string | undefined;
  /** The number whose people are listed, */
  readonly who?: Behind | undefined;
  /** only those of one service or instructor. */
  readonly service?: string | undefined;
  readonly instructor?: string | undefined;
}

/** Without what is not said, so that the address does not name it. */
export const tidy = (place: ReportsPlace): ReportsPlace =>
  Object.fromEntries(Object.entries(place).filter(([, value]) => value !== undefined));

export function readReportsPlace(search: Record<string, unknown>): ReportsPlace {
  const text = (name: string): string | undefined => {
    const value = search[name];
    return typeof value === 'string' && value !== '' ? value : undefined;
  };
  const day = (name: string): string | undefined => {
    const value = text(name);
    return value !== undefined && isDay(value) ? value : undefined;
  };
  // An address can have "30" as a number.
  const period = String(search['period']);
  return tidy({
    studio: text('studio'),
    view: VIEWS.find((one) => one === search['view']),
    period: PERIODS.find((one) => one === period),
    from: day('from'),
    until: day('until'),
    who: BEHIND.find((one) => one === search['who']),
    service: text('service'),
    instructor: text('instructor'),
  });
}

export interface Days {
  readonly from: string;
  readonly until: string;
}

const lastDays = (today: string, count: number): Days => ({
  from: later(today, 1 - count),
  until: today,
});

/** The first and last day. Without a choice, the last 30 days, which always have something in them. */
export function daysOf({ period = '30', from, until }: ReportsPlace, today: string): Days {
  if (period === 'month') {
    return { from: firstDay(monthOf(today)), until: today };
  }
  if (period === 'last-month') {
    const month = monthAfter(monthOf(today), -1);
    return { from: firstDay(month), until: lastDay(month) };
  }
  if (period === 'own') {
    const usual = lastDays(today, 30);
    return { from: from ?? usual.from, until: until ?? usual.until };
  }
  return lastDays(today, Number(period));
}
