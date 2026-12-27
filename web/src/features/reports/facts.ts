import type { Schemas } from '../../api/client.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Behind, Days, ReportsPlace, SalesBehind, View } from './place.ts';

/** What the parts of the page need to know. */
export interface Around {
  readonly place: ReportsPlace;
  readonly days: Days;
  /** Of which studio and days, as the server is asked. */
  readonly asked: Days & { readonly studio_id?: string };
  /** The reader may see who is behind a number. */
  readonly seesNames: boolean;
  /** But not in all the studios of the report. */
  readonly missesSome: boolean;
  /** The reader may see money, */
  readonly seesMoney: boolean;
  /** but not in all the studios of the report. */
  readonly missesMoney: boolean;
}

export interface OneStudio {
  readonly studio_id: string;
  readonly name: string;
}

export type Counts = Schemas['AttendanceCounts'];
export type AttendanceSum = Schemas['AttendanceSum'];
export type FirstVisits = Schemas['FirstVisits'];
export type SalesSum = Schemas['SalesSum'];

/** One number of a report. */
export interface Shown {
  readonly name: Exclude<keyof Counts, 'places'> | 'filled' | StayName | keyof SalesSum;
  readonly now: string;
  readonly before?: string;
  readonly who?: Behind;
  readonly orders?: SalesBehind;
}

type StayName =
  | keyof Schemas['FirstVisitCounts']
  | 'did_not_come_back'
  | 'members_joined'
  | 'members_left'
  | 'members_at_end'
  | 'pass_ended';

/** Numbers in the way of the reader's language. */
export function useNumbers() {
  const language = useLanguage();
  const { none } = useMessages().reportsPage;
  const whole = new Intl.NumberFormat(language);
  const share = new Intl.NumberFormat(language, { style: 'percent' });
  return {
    count: (value: number): string => whole.format(value),
    /** Without anything to count, there is no percentage. */
    percent: (value: number | null | undefined): string =>
      value == null ? none : share.format(value / 100),
  };
}

export const visitsOf = ({ class_visits, private_visits }: Counts): number =>
  class_visits + private_visits;

export const sessionsOf = ({ classes, private_sessions }: Counts): number =>
  classes + private_sessions;

export const goneOf = ({ new_clients, came_back, still_open }: FirstVisits['counts']): number =>
  new_clients - came_back - still_open;

/** Such as "attendance-2027-01-01-2027-01-31.csv". */
export const fileName = (names: Readonly<Record<View, string>>, view: View, days: Days): string =>
  `${names[view]}-${days.from}-${days.until}.csv`;
