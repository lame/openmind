/** Times are kept in minutes. People write and read them in hours. */

/** What was typed in hours, such as "1.5" or "1,5". `null` for what is no time, or no whole minute. */
export function minutesOf(text: string): number | null {
  if (!/^\d{1,3}([.,]\d{1,2})?$/.test(text)) {
    return null;
  }
  const minutes = Math.round(Number(text.replace(',', '.')) * 60);
  return minutes > 0 ? minutes : null;
}

/** As it is typed into a field, such as "1.75". */
export const hoursTyped = (minutes: number | null | undefined): string =>
  minutes == null ? '' : String(Math.round((minutes / 60) * 100) / 100);

/** Such as "1.75", in the way of the language. */
export const hoursText = (minutes: number, language: string): string =>
  new Intl.NumberFormat(language, { maximumFractionDigits: 2 }).format(minutes / 60);
