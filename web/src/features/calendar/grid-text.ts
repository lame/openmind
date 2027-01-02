const at = (day: string): Date => new Date(`${day}T00:00:00Z`);

/** Such as "Tue". */
export const weekdayShort = (day: string, language: string): string =>
  new Intl.DateTimeFormat(language, { weekday: 'short', timeZone: 'UTC' }).format(at(day));

/** The number of the day in its month. */
export const dayNumber = (day: string, language: string): string =>
  new Intl.DateTimeFormat(language, { day: 'numeric', timeZone: 'UTC' }).format(at(day));

/** Such as "9 AM". */
export const hourText = (hour: number, language: string): string =>
  new Intl.DateTimeFormat(language, { hour: 'numeric', timeZone: 'UTC' }).format(
    new Date(Date.UTC(2000, 0, 1, hour)),
  );
