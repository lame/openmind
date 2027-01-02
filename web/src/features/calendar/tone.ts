import type { CSSProperties } from 'react';

/** Sets `--tone` for a box, a chip, a square or a dot, with the quiet colour when there is none. */
export function toneStyle(color: string | undefined): CSSProperties {
  const own: CSSProperties & Record<`--${string}`, string> = {
    '--tone': color ?? 'var(--quiet)',
  };
  return own;
}
