import type { Place } from '../../parts/week-of-studio.tsx';

export const VIEWS = ['day', 'week', 'month', 'list'] as const;
export type View = (typeof VIEWS)[number];
export const BYS = ['teacher', 'room', 'one'] as const;
export type By = (typeof BYS)[number];

export interface CalendarPlace extends Place {
  readonly view?: View | undefined;
  readonly by?: By | undefined;
  /** Several, with commas between them. Nobody chosen means everybody. */
  readonly teacher?: string | undefined;
  readonly room?: string | undefined;
  readonly session?: string | undefined;
  /** The person whose free hours are shown. */
  readonly hours?: string | undefined;
}

const textAt = (search: Record<string, unknown>, name: string): string | undefined => {
  const value = search[name];
  return typeof value === 'string' && value !== '' ? value : undefined;
};

/** What of the calendar the address says, without what is missing or not known. */
export function readCalendarPlace(
  search: Record<string, unknown>,
): Omit<CalendarPlace, 'studio' | 'day'> {
  const view = VIEWS.find((one) => one === search['view']);
  const by = BYS.find((one) => one === search['by']);
  const teacher = textAt(search, 'teacher');
  const room = textAt(search, 'room');
  const session = textAt(search, 'session');
  const hours = textAt(search, 'hours');
  return {
    ...(view !== undefined && { view }),
    ...(by !== undefined && { by }),
    ...(teacher !== undefined && { teacher }),
    ...(room !== undefined && { room }),
    ...(session !== undefined && { session }),
    ...(hours !== undefined && { hours }),
  };
}

export const teachersOf = (place: CalendarPlace): readonly string[] =>
  (place.teacher ?? '')
    .split(',')
    .map((one) => one.trim())
    .filter((one) => one !== '');

export function withTeacher(place: CalendarPlace, id: string): CalendarPlace {
  const teachers = teachersOf(place);
  const kept = teachers.includes(id) ? teachers.filter((one) => one !== id) : [...teachers, id];
  return { ...place, teacher: kept.length === 0 ? undefined : kept.join(',') };
}
