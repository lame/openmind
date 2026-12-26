/** Amounts, as the API writes them: whole numbers of the smallest unit of the currency. */

/** Such as "$150.00". Without a currency, only the number in its smallest unit is certain. */
export function moneyText(amount: number, currency: string | null, language: string): string {
  if (currency === null) {
    return String(amount);
  }
  const look = new Intl.NumberFormat(language, { style: 'currency', currency });
  return look.format(amount / 10 ** digitsOf(currency));
}

const digitsOf = (currency: string): number =>
  new Intl.NumberFormat('en', { style: 'currency', currency }).resolvedOptions()
    .maximumFractionDigits ?? 0;

/** The same as someone types it, such as "150.00". */
export const amountText = (amount: number, currency: string): string =>
  (amount / 10 ** digitsOf(currency)).toFixed(digitsOf(currency));

/** What someone typed, such as "150" or "150.50" or "150,5", in the smallest unit. `null` for what is
 * no amount, or has more digits than the currency. */
export function amountOf(text: string, currency: string): number | null {
  const [, whole, part = ''] = /^(\d{1,9})(?:[.,](\d{1,3}))?$/.exec(text.trim()) ?? [];
  const digits = digitsOf(currency);
  return whole === undefined || part.length > digits
    ? null
    : Number(whole + part.padEnd(digits, '0'));
}
