import { type ReactNode, useEffect, useRef } from 'react';
import style from './panes.module.css';

/** Nobody sees it, or it is only what is around the part that is shown now. */
const isLost = (at: Element | null, part: Element): boolean =>
  at === null || at === document.body || at.contains(part) || at.getClientRects().length === 0;

/**
 * A list, and beside it what is open of it. Where there is room for one of them only, that is the
 * list, until something is opened.
 */
export function Panes({
  list,
  open,
  back,
  children,
}: {
  list: ReactNode;
  /** What someone opened, so it is what they want to see. */
  open: string | undefined;
  /** The way back to the list, where it is out of sight. */
  back: ReactNode;
  children: ReactNode;
}) {
  const inside = useRef<HTMLDivElement>(null);
  const last = useRef(open);
  // What was pressed may be out of sight now, and nobody would hear that something opened.
  useEffect(() => {
    if (last.current === open) {
      return;
    }
    last.current = open;
    const part = inside.current?.children[open === undefined ? 0 : 1];
    if (part !== undefined && isLost(document.activeElement, part)) {
      const title = part.querySelector('h2');
      title?.setAttribute('tabindex', '-1');
      title?.focus();
    }
  }, [open]);
  const isOpen = open !== undefined;
  return (
    <div className={style['panes']}>
      <div ref={inside} className={style['inside']} data-open={isOpen}>
        <div className={style['list']}>{list}</div>
        <div className={style['open']}>
          {isOpen && <div className={style['back']}>{back}</div>}
          {children}
        </div>
      </div>
    </div>
  );
}
