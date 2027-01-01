import { type ReactNode, useEffect, useRef, useState } from 'react';
import style from './table.module.css';

export interface TableRow {
  readonly id: string;
  readonly cells: readonly ReactNode[];
}

/**
 * Whether there is more of it than fits. Then the keyboard has to be able to stop there, because Safari
 * scrolls only what it is in. Where all of it is seen, one more stop would only be in the way.
 */
function useIsWide() {
  const around = useRef<HTMLDivElement>(null);
  const [isWide, setIsWide] = useState(false);
  useEffect(() => {
    const box = around.current;
    const table = box?.firstElementChild;
    if (box == null || table == null) {
      return undefined;
    }
    const sizes = new ResizeObserver(() => {
      setIsWide(box.scrollWidth > box.clientWidth);
    });
    sizes.observe(box);
    sizes.observe(table);
    return () => {
      sizes.disconnect();
    };
  }, []);
  return { around, isWide };
}

/** The first column names the row. The others hold numbers. */
export function Table({ heads, rows }: { heads: readonly string[]; rows: readonly TableRow[] }) {
  const { around, isWide } = useIsWide();
  // Not a landmark: some pages have several tables with the same heads.
  const stop = isWide && {
    tabIndex: 0,
    role: 'group',
    'aria-label': heads.filter((head) => head !== '').join(', '),
  };
  return (
    <div ref={around} className={style['around']} {...stop}>
      <table className={style['table']}>
        <thead>
          <tr>
            {heads.map((head) => (
              <th key={head} scope="col">
                {head}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map(({ id, cells: [name, ...others] }) => (
            <tr key={id}>
              <th scope="row">{name}</th>
              {others.map((cell, place) => (
                <td key={heads[place + 1]}>{cell}</td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
