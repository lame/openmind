import type { ReactNode } from 'react';
import style from './panes.module.css';

/**
 * A list, and beside it what is open of it. Where there is room for one of them only, that is the
 * list, until something is opened.
 */
export function Panes({
  list,
  isOpen,
  back,
  children,
}: {
  list: ReactNode;
  /** Someone opened something, so it is what they want to see. */
  isOpen: boolean;
  /** The way back to the list, where it is out of sight. */
  back: ReactNode;
  children: ReactNode;
}) {
  return (
    <div className={style['panes']}>
      <div className={style['inside']} data-open={isOpen}>
        <div className={style['list']}>{list}</div>
        <div className={style['open']}>
          {isOpen && <div className={style['back']}>{back}</div>}
          {children}
        </div>
      </div>
    </div>
  );
}
