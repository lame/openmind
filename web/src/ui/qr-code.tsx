import { encode } from 'uqr';
import style from './qr-code.module.css';

/** The rows of the code with its white edge. True is a dark dot. */
export const codeOf = (text: string): readonly (readonly boolean[])[] =>
  encode(text, { border: 4 }).data;

/** Always dark on white, because some cameras cannot read it the other way round. */
export function QrCode({ text, label }: { text: string; label: string }) {
  const rows = codeOf(text);
  const size = rows.length;
  const dots = rows.flatMap((row, y) =>
    row.flatMap((isDark, x) => (isDark ? [`M${x} ${y}h1v1h-1z`] : [])),
  );
  return (
    <svg className={style['code']} viewBox={`0 0 ${size} ${size}`} role="img" aria-label={label}>
      <path d={dots.join('')} />
    </svg>
  );
}
