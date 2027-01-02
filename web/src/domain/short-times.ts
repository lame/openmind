import { dayAs, inUtc } from './days.ts';

// Short forms for the calendar of the staff. They are not in `days.ts`, because that one is in the
// first load of every page.

/** Such as "Tue, Jan 5". */
export const shortDayText = (day: string, language: string): string =>
  dayAs(day, language, { weekday: 'short', month: 'short', day: 'numeric' });

/** Such as "January 5". */
export const monthDayText = (day: string, language: string): string =>
  dayAs(day, language, { month: 'long', day: 'numeric' });

/** Such as "Jan 4 – 10". */
export function daysText(first: string, last: string, language: string): string {
  const format = new Intl.DateTimeFormat(language, {
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });
  return format.formatRange(inUtc(first), inUtc(last));
}

/** Such as "6:30 – 7:30 PM", also when it goes past midnight. */
export function spanText(from: string, minutes: number, language: string): string {
  const [hours = '0', rest = '0'] = from.split(':');
  const start = Number(hours) * 60 + Number(rest);
  const end = (start + minutes) % (24 * 60);
  // Both ends stand on the same day, so that only their times are written.
  const at = (since: number): Date => new Date(Date.UTC(2000, 0, 1, 0, since));
  return new Intl.DateTimeFormat(language, { timeStyle: 'short', timeZone: 'UTC' }).formatRange(
    at(start),
    at(end),
  );
}

/** As short as fits in a small box, such as "9:30" or "9" in English. */
export function clockShort(time: string, language: string): string {
  const parts = new Intl.DateTimeFormat(language, {
    timeStyle: 'short',
    timeZone: 'UTC',
  }).formatToParts(new Date(`2000-01-01T${time}:00Z`));
  if (!parts.some(({ type }) => type === 'dayPeriod')) {
    return parts.map(({ value }) => value).join('');
  }
  const isWhole = parts.find(({ type }) => type === 'minute')?.value === '00';
  return parts
    .filter((part, index) => {
      if (part.type === 'dayPeriod') {
        return false;
      }
      if (!isWhole) {
        return true;
      }
      return part.type !== 'minute' && parts[index + 1]?.type !== 'minute';
    })
    .map(({ value }) => value)
    .join('')
    .trim();
}
