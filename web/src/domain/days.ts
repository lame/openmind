/** Days without a time, as the API writes them: `2027-01-05`. */

/** Such as "Tuesday, January 5". What is no day stays as it is. */
export function dayText(day: string, language: string): string {
  const at = new Date(`${day}T00:00:00Z`);
  return Number.isNaN(at.getTime())
    ? day
    : new Intl.DateTimeFormat(language, {
        weekday: 'long',
        month: 'long',
        day: 'numeric',
        timeZone: 'UTC',
      }).format(at);
}

/** The day and time of a moment, on the clock of the reader. */
export const momentText = (moment: string, language: string): string =>
  new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short' }).format(
    new Date(moment),
  );
