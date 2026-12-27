import { type ReactNode, useId, useLayoutEffect, useRef } from 'react';
import { foldLinks } from './fold.ts';
import style from './links.module.css';

/**
 * Links in lines. Where they would fill too many, they fold into one button that shows them.
 * They stay links in the order of the keyboard, not the choices of a menu.
 */
export function Links({
  label,
  folded,
  look,
  most,
  first,
  children,
}: {
  label: string;
  /** What the button says when they are folded. */
  folded: string;
  look: string | undefined;
  /** How many lines they may fill. */
  most: number;
  /** Stays outside of the button. */
  first?: ReactNode;
  children: ReactNode;
}) {
  const id = useId();
  const around = useRef<HTMLElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(
    () =>
      around.current === null || button.current === null || list.current === null
        ? undefined
        : foldLinks(around.current, button.current, list.current, most),
    [most],
  );
  return (
    <nav ref={around} className={`${style['links'] ?? ''} ${look ?? ''}`} aria-label={label}>
      {first}
      <button ref={button} type="button" className={style['opens']} popoverTarget={id} hidden>
        {folded}
      </button>
      <div ref={list} id={id} className={style['list']}>
        {children}
      </div>
    </nav>
  );
}
