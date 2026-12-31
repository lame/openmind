import { type Cents, cents } from './cents.ts';
import { decimalOf, wholeOf } from './exact.ts';

/** Amounts, as the API writes them: whole numbers of the smallest unit of the currency. */

/** Such as "$150.00". Without a currency, only the number in its smallest unit is certain. */
export function moneyText(amount: Cents, currency: string | null, language: string): string {
  if (currency === null) {
    return String(amount);
  }
  const digits = digitsOf(currency);
  const look = new Intl.NumberFormat(language, {
    style: 'currency',
    currency,
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  });
  return look.format(decimalOf(amount, digits));
}

/** Whose smallest unit is no hundredth, or that have none. The server has the same list and takes no
 * studio in one. */
export const WITHOUT_CENTS: ReadonlySet<string> = new Set(
  (
    'BHD BIF CLF CLP DJF GNF IQD ISK JOD JPY KMF KRW KWD LYD MGA OMR PYG RWF TND UGX ' +
    'UYI UYW VND VUV XAF XAG XAU XBA XBB XBC XBD XDR XOF XPD XPF XPT XSU XTS XUA XXX'
  ).split(' '),
);

/** Not what `Intl` would show: it leaves out the hundredths of some that have them, such as COP. */
const digitsOf = (currency: string): number => (WITHOUT_CENTS.has(currency) ? 0 : 2);

/** The same as someone types it, such as "150.00". */
export const amountText = (amount: Cents, currency: string): string =>
  decimalOf(amount, digitsOf(currency));

/** What someone typed, such as "150" or "150.50" or "150,5", in the smallest unit. `null` for what is
 * no amount, or has more digits than the currency. */
export function amountOf(text: string, currency: string): Cents | null {
  const amount = wholeOf(text, digitsOf(currency), 9);
  return amount === null ? null : cents(amount);
}
