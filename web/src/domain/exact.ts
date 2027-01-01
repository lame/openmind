/** Decimals are read and written digit by digit here, so nothing is ever a fraction on the way. */

const isDecimal = (text: string): text is `${number}` => /^-?\d+(\.\d+)?$/.test(text);

/** What was typed, such as "8.875" or "8,875", in whole parts of its last decimal: 88750 with four of
 * them. `null` for what is no such number, or is finer. */
export function wholeOf(typed: string, decimals: number, mostDigits: number): number | null {
  const [, whole, part = ''] = /^(\d+)(?:[.,](\d+))?$/.exec(typed.trim()) ?? [];
  return whole === undefined || whole.length > mostDigits || part.length > decimals
    ? null
    : Number(whole + part.padEnd(decimals, '0'));
}

/** The other way: "19.99" for 1999 with two decimals. The number is a whole one. */
export function decimalOf(number: number, decimals: number): `${number}` {
  const digits = String(Math.abs(number)).padStart(decimals + 1, '0');
  const point = digits.length - decimals;
  const part = decimals === 0 ? '' : `.${digits.slice(point)}`;
  const text = `${number < 0 ? '-' : ''}${digits.slice(0, point)}${part}`;
  if (!isDecimal(text)) {
    throw new RangeError(`${String(number)} is no whole number`);
  }
  return text;
}
