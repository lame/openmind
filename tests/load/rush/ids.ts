import { createHash } from 'node:crypto';

const LETTERS = '0123456789abcdefghjkmnpqrstvwxyz';

/**
 * An id as Openmind makes them: first when, then 80 random bits. Plain numbers would do for the
 * database, but they pack so well that a backup of them would be far smaller than a real one.
 */
export function id(prefix: string, number: number): string {
  let when = '';
  for (let left = number; left > 0; left = Math.floor(left / 32)) {
    when = `${LETTERS[left % 32] ?? ''}${when}`;
  }
  const random = createHash('sha256')
    .update(`${prefix} ${String(number)}`)
    .digest();
  const tail = Array.from(random.subarray(0, 16), (byte) => LETTERS[byte % 32]).join('');
  return `${prefix}_01${when.padStart(8, '0')}${tail}`;
}

export const person = (number: number): string => id('per', number + 1);
export const studio = (number: number): string => id('stu', number + 1);

/** A browser's secret, made from a number, so that the one who sends requests knows it too. */
export const secretOf = (number: number): string =>
  createHash('sha256')
    .update(`made-up browser ${String(number)}`)
    .digest('base64url');
