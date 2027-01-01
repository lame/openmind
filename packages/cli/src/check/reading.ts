/** Minutes since midnight, by the clock of that zone. */
export function clockIn(moment: number, zone: string): number {
  const said = new Intl.DateTimeFormat('en-GB', {
    timeZone: zone,
    hour: '2-digit',
    minute: '2-digit',
  }).format(new Date(moment));
  const [hours, minutes] = said.split(':').map(Number);
  return (hours ?? 0) * 60 + (minutes ?? 0);
}

const CLOCK =
  /(?<![\d:.,$€£])(\d{1,2})(?:[:.](\d{2})(?::\d{2})?)?(?:\s*([ap])\.?\s?m\b\.?)?(?![\d:])/giu;

export interface Clock {
  readonly said: string;
  /** Minutes of the day. Two, if nobody says which half of the day is meant. */
  readonly at: readonly number[];
}

/** The hours that are meant, or none if it is no time. */
function hoursOf(hours: string, half: string | undefined): readonly number[] {
  const hour = Number(hours);
  if (half !== undefined) {
    const isHalf = hour >= 1 && hour <= 12;
    return isHalf ? [(hour % 12) + (half.toLowerCase() === 'p' ? 12 : 0)] : [];
  }
  const isEither = hour >= 1 && hour <= 12 && !hours.startsWith('0');
  return isEither ? [hour % 12, (hour % 12) + 12] : hour < 24 ? [hour] : [];
}

/** The times of day in a text, such as `9:30 AM`, `9 a. m.` or `21:30`. A mere number is none. */
export function clocksIn(text: string): readonly Clock[] {
  return [...text.matchAll(CLOCK)].flatMap(([said, hours = '', minutes, half]) => {
    const isTime = half !== undefined || (minutes !== undefined && said.includes(':'));
    const at = hoursOf(hours, half).map((hour) => hour * 60 + Number(minutes ?? 0));
    return isTime && Number(minutes ?? 0) < 60 && at.length > 0 ? [{ said: said.trim(), at }] : [];
  });
}

/** Such as `9:30 AM`, with which every site can compare its own. */
export function clock(at: number): string {
  const hour = Math.floor(at / 60);
  const minutes = String(at % 60).padStart(2, '0');
  return `${hour % 12 === 0 ? 12 : hour % 12}:${minutes} ${hour < 12 ? 'AM' : 'PM'}`;
}

/** Openmind counts each currency in hundredths, also where `Intl` would leave them out. */
const DIGITS = 2;

export const money = (amount: number, currency: string): string =>
  new Intl.NumberFormat('en', {
    style: 'currency',
    currency,
    minimumFractionDigits: DIGITS,
  }).format(amount / 100);

/** `150` or `150.00`, as programs write it, in cents. `null` for what is no price. It is read digit by
 * digit, because a fraction would only come near. */
export function unitsIn(price: string): number | null {
  const [, whole, part = ''] = /^(\d{1,12})(?:\.(\d+?)0*)?$/.exec(price.trim()) ?? [];
  const units =
    whole === undefined || part.length > DIGITS ? null : whole + part.padEnd(DIGITS, '0');
  return units === null ? null : Number(units);
}

const quoted = (text: string) => text.replaceAll(/[$.*+?^{}()|[\]\\]/g, '\\$&');

/** `1,500.00`, `1.500,00` and `1500` are the same. */
function amountOf(said: string): number {
  const [, whole = said, part = ''] = /^(.*)[.,](\d{1,2})$/.exec(said) ?? [];
  return Number(whole.replaceAll(/\D/g, '') + part.padEnd(DIGITS, '0'));
}

export interface Amount {
  readonly said: string;
  readonly amount: number;
}

/** What one saves is no price. */
const isSaved = (before: string, after: string) =>
  /(?:\bsave|\bsaves|\bahorra|\bahorras|[-−–])\s*(?:up to |hasta )?$/iu.test(before) ||
  /^\s*(?:off\b|de descuento|discount)/iu.test(after);

/**
 * The amounts of that currency in a text, in its smallest unit. In `10 $150` and `150 € 10`, only
 * people see which number is meant. So each way to read it is given, and one that is right is enough.
 */
export function moneyIn(text: string, currency: string): readonly Amount[] {
  const parts = new Intl.NumberFormat('en', {
    style: 'currency',
    currency,
    currencyDisplay: 'narrowSymbol',
  }).formatToParts(1);
  const symbol = parts.find(({ type }) => type === 'currency')?.value ?? currency;
  const sign = `(?:${quoted(symbol)}|${quoted(currency)})`;
  const numbers = [
    String.raw`(?<!\d)\d[\d.,]*(?<=\d)`,
    String.raw`(?<!\d)\d{1,3}(?:[\s'’]\d{3})+(?:[.,]\d{1,2})?(?!\d)`,
  ];
  const ways = numbers.flatMap((number) => [`${sign}\\s?(${number})`, `(${number})\\s?${sign}`]);
  return ways.flatMap((way) =>
    [...text.matchAll(new RegExp(way, 'gu'))]
      .filter(
        ({ 0: said, index }) =>
          !isSaved(text.slice(0, index).slice(-20), text.slice(index + said.length)),
      )
      .map(({ 0: said, 1: number = '' }) => ({ said, amount: amountOf(number) })),
  );
}
