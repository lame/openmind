/** Hundredths of a percent, as the server has them, from what someone typed as percent. */
export function toBps(typed: string): number {
  const bps = Math.round(Number(typed) * 100);
  return bps >= 0 && bps <= 10_000 ? bps : 0;
}

/** As equal as whole percents allow. What is left goes to the first. */
export const equalParts = (count: number): readonly number[] =>
  Array.from({ length: count }, (_, place) => {
    const part = Math.floor(100 / count);
    return place === 0 ? 100 - part * (count - 1) : part;
  });
