import { type ReactNode, useId } from 'react';
import style from './panel.module.css';

/** A button that opens a small panel beside it, and on a phone at the lower edge of the screen. What
 * is chosen in it holds at once, so there is nothing to send. */
export function Panel({
  label,
  close,
  children,
}: {
  label: string;
  /** What the button says that closes it. */
  close: string;
  children: ReactNode;
}) {
  const id = useId();
  return (
    <div className={style['around']}>
      <button type="button" className={style['opens']} popoverTarget={id}>
        {label}
      </button>
      <div id={id} popover="auto" role="group" aria-label={label} className={style['panel']}>
        {children}
        <button
          type="button"
          className={style['closes']}
          popoverTarget={id}
          popoverTargetAction="hide"
        >
          {close}
        </button>
      </div>
    </div>
  );
}
