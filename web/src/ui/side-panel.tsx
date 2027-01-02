import {
  type ReactNode,
  type RefObject,
  useCallback,
  useEffect,
  useId,
  useRef,
  useState,
} from 'react';
import { Losing } from './page.tsx';
import style from './side-panel.module.css';
import { hasTyped } from './typed-in.ts';

export interface Leaving {
  readonly place: RefObject<HTMLElement | null>;
  readonly leave: (then: () => void) => void;
  readonly losing: ReactNode;
}

/** Closing or moving away from what was typed asks once before it is gone. */
export function useLeaving(): Leaving {
  const place = useRef<HTMLElement>(null);
  const [pending, setPending] = useState<{
    readonly at: Element | null;
    readonly then: () => void;
  }>();
  const leave = useCallback((then: () => void) => {
    const box = place.current;
    if (box !== null && hasTyped(box)) {
      setPending((one) =>
        one === undefined ? { at: document.activeElement, then } : { at: one.at, then },
      );
      return;
    }
    setPending(undefined);
    then();
  }, []);
  const losing =
    pending === undefined ? null : (
      <Losing
        onStay={() => {
          const at = pending.at;
          setPending(undefined);
          if (at instanceof HTMLElement) {
            at.focus();
          }
        }}
        onBack={() => {
          setPending(undefined);
        }}
        onLeave={() => {
          const then = pending.then;
          setPending(undefined);
          then();
        }}
      />
    );
  return { place, leave, losing };
}

function isCovered(): boolean {
  if (document.querySelector('dialog[open]') !== null) {
    return true;
  }
  return [...document.querySelectorAll('[popover]')].some((one) => {
    if (one.hasAttribute('data-open')) {
      return true;
    }
    try {
      return one.matches(':popover-open');
    } catch {
      return false;
    }
  });
}

/** The details of something, beside what it belongs to. On a phone it comes from below. */
export function SidePanel({
  title,
  steps,
  closing,
  onClose,
  leaving,
  status,
  isStatusShown = false,
  children,
}: {
  title: string;
  /** To whatever stands before and after it. */
  steps?: ReactNode;
  /** What the × is called for who listens. */
  closing: string;
  onClose: () => void;
  leaving: Leaving;
  /** Told to whoever listens, or shown under the head while `isStatusShown`. */
  status?: ReactNode;
  isStatusShown?: boolean;
  children: ReactNode;
}) {
  const { place, losing, leave } = leaving;
  const id = useId();
  const titleRef = useRef<HTMLHeadingElement>(null);
  const headRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    titleRef.current?.focus();
  }, []);
  useEffect(() => {
    const head = headRef.current;
    const panel = head?.parentElement;
    if (head === null || panel === null || panel === undefined) {
      return undefined;
    }
    const fit = () => {
      panel.style.setProperty('--head-height', `${String(head.offsetHeight)}px`);
    };
    fit();
    if (typeof ResizeObserver === 'undefined') {
      return undefined;
    }
    const sizes = new ResizeObserver(fit);
    sizes.observe(head);
    return () => {
      sizes.disconnect();
    };
  }, []);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || isCovered()) {
        return;
      }
      event.preventDefault();
      leave(onClose);
    };
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('keydown', onKey);
    };
  }, [leave, onClose]);
  return (
    <aside ref={place} data-panel aria-labelledby={id} className={style['panel']}>
      <div ref={headRef} className={style['head']}>
        <h2 ref={titleRef} id={id} tabIndex={-1} className={style['title']}>
          {title}
        </h2>
        {steps !== undefined && <div className={style['steps']}>{steps}</div>}
        <button
          type="button"
          className={style['close']}
          aria-label={closing}
          onClick={() => {
            leave(onClose);
          }}
        >
          ×
        </button>
      </div>
      <p role="status" className={style[isStatusShown ? 'said' : 'heard']}>
        {status}
      </p>
      {losing}
      <div className={style['body']}>{children}</div>
    </aside>
  );
}
