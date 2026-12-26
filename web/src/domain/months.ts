import { later } from './days.ts';

/** A month, such as "2027-01". */
export const isMonth = (text: string): boolean => /^\d{4}-(0[1-9]|1[0-2])$/.test(text);

export const monthOf = (day: string): string => day.slice(0, 7);

export const firstDay = (month: string): string => `${month}-01`;

/** The month before is -1. */
export const monthAfter = (month: string, by: 1 | -1): string =>
  monthOf(later(firstDay(month), by === 1 ? 31 : -1));

export const lastDay = (month: string): string => later(firstDay(monthAfter(month, 1)), -1);

/** Such as "January 2027". */
export const monthText = (month: string, language: string): string =>
  new Intl.DateTimeFormat(language, { month: 'long', year: 'numeric', timeZone: 'UTC' }).format(
    new Date(`${firstDay(month)}T00:00:00Z`),
  );
