import { later, weekOf } from './days.ts';

/** A month, such as "2027-01". */
export const isMonth = (text: string): boolean => /^\d{4}-(0[1-9]|1[0-2])$/.test(text);

export const monthOf = (day: string): string => day.slice(0, 7);

export const firstDay = (month: string): string => `${month}-01`;

/** The month before is -1. */
export const monthAfter = (month: string, by: 1 | -1): string =>
  monthOf(later(firstDay(month), by === 1 ? 31 : -1));

export const lastDay = (month: string): string => later(firstDay(monthAfter(month, 1)), -1);

/** Every day of the weeks that the month touches, from Monday to Sunday. */
export function weeksOfMonth(month: string): string[] {
  const first = weekOf(firstDay(month))[0] ?? firstDay(month);
  const last = weekOf(lastDay(month))[6] ?? lastDay(month);
  const days: string[] = [];
  for (let day = first; day <= last; day = later(day, 1)) {
    days.push(day);
  }
  return days;
}

/** Such as "January 2027". */
export const monthText = (month: string, language: string): string =>
  new Intl.DateTimeFormat(language, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
    new Date(`${firstDay(month)}T00:00:00Z`),
  );
