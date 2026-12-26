/** Days without a time, as the API writes them: `2027-01-05`. */

/** What is no day stays as it is. */
function dayAs(day: string, language: string, look: Intl.DateTimeFormatOptions): string {
  const at = new Date(`${day}T00:00:00Z`);
  return Number.isNaN(at.getTime())
    ? day
    : new Intl.DateTimeFormat(language, { ...look, timeZone: 'UTC' }).format(at);
}

/** Such as "Tuesday, January 5". */
export const dayText = (day: string, language: string): string =>
  dayAs(day, language, { weekday: 'long', month: 'long', day: 'numeric' });

/** With its year, for a day that is far away, such as "June 30, 1990". */
export const dateText = (day: string, language: string): string =>
  dayAs(day, language, { dateStyle: 'long' });

const DAY = 24 * 60 * 60 * 1000;
const inUtc = (day: string): Date => new Date(`${day}T00:00:00Z`);
const written = (at: Date): string => at.toISOString().slice(0, 10);

/** The day that a clock in this time zone shows. */
export function dayIn(zone: string, at: Date): string {
  // Swedes write a day the way the API does.
  return new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeZone: zone }).format(at);
}

export const later = (day: string, days: number): string =>
  written(new Date(inUtc(day).getTime() + days * DAY));

/** The place of a day in its week, from Monday, 0, to Sunday, 6. */
export const placeInWeek = (day: string): number => (inUtc(day).getUTCDay() + 6) % 7;

/** The seven days of its week, from Monday. */
export function weekOf(day: string): string[] {
  const monday = later(day, -placeInWeek(day));
  return [0, 1, 2, 3, 4, 5, 6].map((days) => later(monday, days));
}

export const isDay = (text: string): boolean =>
  /^\d{4}-\d{2}-\d{2}$/.test(text) && !Number.isNaN(inUtc(text).getTime());

/** `18:30` as people write it. */
export const timeText = (time: string, language: string): string =>
  new Intl.DateTimeFormat(language, { timeStyle: 'short', timeZone: 'UTC' }).format(
    new Date(`2000-01-01T${time}:00Z`),
  );

/** The day and time of a moment, on the clock of the reader. */
export const isInstant = (text: string): boolean =>
  /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:\d{2})$/.test(text);

/** With the zone, for what someone has to be sure of. */
export const instantText = (moment: string, language: string): string =>
  new Intl.DateTimeFormat(language, {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    hour: 'numeric',
    minute: 'numeric',
    timeZoneName: 'short',
  }).format(new Date(moment));

export const momentText = (moment: string, language: string): string =>
  new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short' }).format(
    new Date(moment),
  );
