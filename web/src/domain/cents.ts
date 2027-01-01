declare const unit: unique symbol;

/**
 * An amount in whole cents, as the API writes it: 1999 is 19.99. It is no other number, so a count, a
 * percentage or the result of a calculation can't stand where an amount belongs. Only what is in
 * this file calculates with it, and a lint rule keeps it so.
 */
export type Cents = number & { readonly [unit]: 'cents' };

export const isCents = (number: number): number is Cents => Number.isSafeInteger(number);

/** Throws for a fraction, and for what is too large to be exact. Nothing is ever rounded here. */
export function cents(number: number): Cents {
  if (!isCents(number)) {
    throw new RangeError(`${String(number)} is no amount in whole cents`);
  }
  return number;
}

export const ZERO = cents(0);

export const sumOf = (amounts: readonly Cents[]): Cents =>
  amounts.reduce((sum, amount) => cents(sum + amount), ZERO);

export const minus = (one: Cents, other: Cents): Cents => cents(one - other);

export const negated = (amount: Cents): Cents => cents(0 - amount);

export const times = (amount: Cents, count: number): Cents => cents(amount * count);

/** Without the sign. */
export const sizeOf = (amount: Cents): Cents => cents(Math.abs(amount));

export const smaller = (one: Cents, other: Cents): Cents => (one < other ? one : other);

/** For what only takes a plain number, such as Stripe's form. Nothing is calculated with it. */
export const plainOf = (amount: Cents): number => amount;
