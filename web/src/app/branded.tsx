import type { CSSProperties, ReactNode } from 'react';
import { readableOn } from '../domain/color.ts';

/** The same two as `--paper` in tokens.css. */
const LIGHT = '#fdfcfa';
const DARK = '#17191c';

/** Gives everything inside the company's colour, in a shade that can be read. */
export function Branded({
  color,
  children,
}: {
  color: string | null | undefined;
  children: ReactNode;
}) {
  const [day, night] = [readableOn(color ?? '', LIGHT), readableOn(color ?? '', DARK)];
  const own: CSSProperties & Record<`--${string}`, string> =
    day === undefined || night === undefined
      ? {}
      : {
          '--accent': `light-dark(${day}, ${night})`,
          '--on-accent': `light-dark(${LIGHT}, ${DARK})`,
        };
  return <div style={own}>{children}</div>;
}
