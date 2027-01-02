import { type ReactNode, useId, useLayoutEffect, useRef, useState } from 'react';
import { foldDown } from './fold-down.ts';
import style from './fold-down.module.css';

function useFolding(looks: boolean) {
  const around = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const list = useRef<HTMLDivElement>(null);
  useLayoutEffect(
    () =>
      around.current === null || button.current === null || list.current === null
        ? undefined
        : foldDown({ around: around.current, button: button.current, list: list.current, looks }),
    [looks],
  );
  return { around, button, list };
}

/**
 * A link, and beside it an arrow with what else belongs there. The link is there at once. The list
 * opens for a mouse that stands on either, and for the keyboard and a finger by the arrow.
 * They stay links in the order of the keyboard, not the choices of a menu.
 */
export function FoldDown({
  head,
  said,
  children,
}: {
  head: ReactNode;
  /** What the arrow is called for who listens. */
  said: string;
  children: ReactNode;
}) {
  const id = useId();
  const { around, button, list } = useFolding(true);
  return (
    <div ref={around} className={style['around']}>
      {head}
      <button
        ref={button}
        type="button"
        className={style['arrow']}
        aria-label={said}
        popoverTarget={id}
      />
      <div ref={list} id={id} popover="auto" className={style['over']}>
        {children}
      </div>
    </div>
  );
}

/** A button with words, and the links that it shows over the page. */
export function Opens({
  label,
  holdsHere = false,
  children,
}: {
  label: string;
  /** Whether the open page is behind it. */
  holdsHere?: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const { around, button, list } = useFolding(false);
  return (
    <div ref={around} className={style['around']}>
      <button
        ref={button}
        type="button"
        className={style['opens']}
        popoverTarget={id}
        data-here={holdsHere || undefined}
      >
        {label}
      </button>
      <div ref={list} id={id} popover="auto" className={style['atEnd']}>
        {children}
      </div>
    </div>
  );
}

/** Folds open in its place, in a list that is open itself. */
export function Fold({
  head,
  label,
  startsOpen,
  children,
}: {
  /** A link beside the arrow. Without it, the words are the button. */
  head?: ReactNode;
  label: string;
  startsOpen: boolean;
  children: ReactNode;
}) {
  const id = useId();
  const [isShown, setIsShown] = useState(startsOpen);
  return (
    <div className={style['fold']}>
      <div className={style['line']}>
        {head}
        <button
          type="button"
          className={style[head === undefined ? 'words' : 'arrow']}
          aria-label={head === undefined ? undefined : label}
          aria-expanded={isShown}
          aria-controls={id}
          onClick={() => {
            setIsShown((before) => !before);
          }}
        >
          {head === undefined && label}
        </button>
      </div>
      <div id={id} className={style['inside']} hidden={!isShown}>
        {children}
      </div>
    </div>
  );
}
