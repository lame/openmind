/** Amounts, as the API writes them: whole numbers of the smallest unit of the currency. */

/** Such as "$150.00". Without a currency, only the number in its smallest unit is certain. */
export function moneyText(amount: number, currency: string | null, language: string): string {
  if (currency === null) {
    return String(amount);
  }
  const look = new Intl.NumberFormat(language, { style: 'currency', currency });
  const digits = look.resolvedOptions().maximumFractionDigits ?? 0;
  return look.format(amount / 10 ** digits);
}
