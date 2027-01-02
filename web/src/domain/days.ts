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

/** Such as "Tue, Jan 5". */
export const shortDayText = (day: string, language: string): string =>
  dayAs(day, language, { weekday: 'short', month: 'short', day: 'numeric' });

/** The name of a day of the week, from 1 for Monday to 7 for Sunday. */
export const weekdayText = (day: number, language: string): string =>
  // A Monday was the first of January 2024.
  dayAs(`2024-01-0${String(day)}`, language, { weekday: 'long' });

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

/** Such as "Jan 4 – 10". */
export function daysText(first: string, last: string, language: string): string {
  const format = new Intl.DateTimeFormat(language, {
    month: 'short',
    day: 'numeric',
    timeZone: 'UTC',
  });
  return format.formatRange(inUtc(first), inUtc(last));
}

/** The place of a day in its week, from Monday, 0, to Sunday, 6. */
export const placeInWeek = (day: string): number => (inUtc(day).getUTCDay() + 6) % 7;

/** The seven days of its week, from Monday. */
export function weekOf(day: string): string[] {
  const monday = later(day, -placeInWeek(day));
  return [0, 1, 2, 3, 4, 5, 6].map((days) => later(monday, days));
}

/** Not the 30th of February either, which JavaScript reads as a day in March. */
export const isDay = (text: string): boolean =>
  !Number.isNaN(inUtc(text).getTime()) && written(inUtc(text)) === text;

/** `18:30` as people write it. */
export const timeText = (time: string, language: string): string =>
  new Intl.DateTimeFormat(language, { timeStyle: 'short', timeZone: 'UTC' }).format(
    new Date(`2000-01-01T${time}:00Z`),
  );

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

export interface OnClock {
  readonly day: string;
  readonly time: string;
}

/** What a clock in this time zone shows at a moment. */
export function onClock(zone: string, moment: string | Date): OnClock {
  const look = { dateStyle: 'short', timeStyle: 'short', timeZone: zone } as const;
  const [day = '', time = ''] = new Intl.DateTimeFormat('sv-SE', look)
    .format(new Date(moment))
    .split(' ');
  return { day, time };
}

/** The moment when a clock in this time zone shows this. If it skips the time, an hour later. */
export function momentOn(zone: string, { day, time }: OnClock): string {
  const wanted = new Date(`${day}T${time}:00Z`).getTime();
  /** How far the clock is ahead of UTC. */
  const ahead = (at: number): number => {
    const shown = onClock(zone, new Date(at));
    return new Date(`${shown.day}T${shown.time}:00Z`).getTime() - at;
  };
  // The first try can be on the other side of a change of the clock.
  const near = wanted - ahead(wanted);
  const exact = wanted - ahead(near);
  const isShown = exact + ahead(exact) === wanted;
  return new Date(isShown ? exact : Math.max(near, exact)).toISOString();
}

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

/** On the clock of a place, or, without one, on that of the reader. */
export const momentText = (moment: string, language: string, timeZone?: string): string =>
  new Intl.DateTimeFormat(language, { dateStyle: 'medium', timeStyle: 'short', timeZone }).format(
    new Date(moment),
  );

/** Day and time on the clock of the studio, such as "Friday, January 8, 6:00 AM". */
export function clockText(zone: string, moment: string, language: string): string {
  const { day, time } = onClock(zone, moment);
  return `${dayText(day, language)}, ${timeText(time, language)}`;
}

/** The time on the reader's own clock, for what ends within the hour. */
export const hereText = (at: string, language: string): string =>
  new Intl.DateTimeFormat(language, { timeStyle: 'short' }).format(new Date(at));
