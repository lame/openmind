/** Times are kept in minutes. People write them as they like, and read them in hours and minutes. */

const whole = (digits: string | undefined): number => Number(digits ?? 0);

/** Such as "1:45". */
const CLOCK = /^(\d{1,3}):([0-5]\d)$/;
/** Such as "1.5", "1,5" or "1.5 h". */
const DECIMAL = /^(\d{1,3}(?:[.,]\d{1,2})?)\s*(?:h(?:ours?|oras?|rs?)?)?$/i;
/** Such as "1 h 45 min", "2h", "45 min" or "1 h 5". */
const WORDS =
  /^(?:(\d{1,3})\s*h(?:ours?|oras?|rs?)?)?\s*(?:(\d{1,3})\s*(?:m(?:in(?:s|utes?|utos?)?)?)?)?$/i;

/** What was typed, in minutes. `null` for what is no time, or no whole minute. */
export function minutesOf(typed: string): number | null {
  const text = typed.trim();
  const decimal = DECIMAL.exec(text)?.[1];
  const parts = CLOCK.exec(text) ?? WORDS.exec(text);
  const minutes =
    decimal !== undefined
      ? Math.round(Number(decimal.replace(',', '.')) * 60)
      : whole(parts?.[1]) * 60 + whole(parts?.[2]);
  return minutes > 0 ? minutes : null;
}

const inParts = (minutes: number): readonly [hours: number, rest: number] => [
  Math.floor(minutes / 60),
  minutes % 60,
];

/** As it is typed into a field, such as "1:45". */
export function hoursTyped(minutes: number | null | undefined): string {
  if (minutes == null) {
    return '';
  }
  const [hours, rest] = inParts(minutes);
  return `${String(hours)}:${String(rest).padStart(2, '0')}`;
}

/** Such as "1 h 45 min", to the minute. English and Spanish write it the same way. */
export function lengthText(minutes: number): string {
  const [hours, rest] = inParts(minutes);
  return [hours > 0 && `${String(hours)} h`, (rest > 0 || hours === 0) && `${String(rest)} min`]
    .filter((part) => part !== false)
    .join(' ');
}

/** For a program that calculates with it, such as "1.75". It has a point in every language. */
export const hoursAsNumber = (minutes: number): string =>
  String(Math.round((minutes / 60) * 100) / 100);

/** Such as "1.75", in the way of the language. */
export const hoursText = (minutes: number, language: string): string =>
  new Intl.NumberFormat(language, { maximumFractionDigits: 2 }).format(minutes / 60);
