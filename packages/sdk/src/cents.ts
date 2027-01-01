declare const unit: unique symbol;

/**
 * An amount in whole cents: 1999 is 19.99. Openmind gives them, and a site only shows them. It is a
 * plain number to JavaScript.
 */
export type Cents = number & { readonly [unit]: 'cents' };

const isCents = (number: number): number is Cents => Number.isSafeInteger(number);

/** For an amount that someone chose, such as of a gift card. Throws for a part of a cent. */
export function cents(number: number): Cents {
  if (!isCents(number)) {
    throw new RangeError(`${String(number)} is no amount in whole cents`);
  }
  return number;
}
