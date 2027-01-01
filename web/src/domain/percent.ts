import { wholeOf } from './exact.ts';

/** Hundredths of a percent, as the server has them, from what someone typed as percent. */
export function toBps(typed: string): number {
  const bps = Math.round(Number(typed) * 100);
  return bps >= 0 && bps <= 10_000 ? bps : 0;
}

/** Whether `toBps` reads what was typed as it was meant. Nothing typed is 0. */
export const isPercent = (typed: string): boolean => Number(typed) >= 0 && Number(typed) <= 100;

/** As equal as whole percents allow. What is left goes to the first. */
export const equalParts = (count: number): readonly number[] =>
  Array.from({ length: count }, (_, place) => {
    const part = Math.floor(100 / count);
    return place === 0 ? 100 - part * (count - 1) : part;
  });

/** Such as 1250 for "12.5", where a share of money hangs on it. `null` for what is no percentage, or a
 * finer one. */
export function bpsOf(typed: string): number | null {
  const bps = wholeOf(typed, 2, 3);
  return bps === null || bps > 10_000 ? null : bps;
}

/** Such as 88750 for "8.875", as taxes need it. `null` for what is no percentage, or a finer one. */
export function millionthsOf(typed: string): number | null {
  const millionths = wholeOf(typed, 4, 3);
  return millionths === null || millionths > 1_000_000 ? null : millionths;
}
