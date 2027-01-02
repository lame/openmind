import { type RefObject, useEffect, useRef } from 'react';
import { isArrow } from '../../domain/arrows.ts';
import { type Step, stepOf } from '../../domain/moving.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { isDialogOpen } from '../../ui/page.tsx';
import type { Column, Session, StaffLine } from './columns.ts';
import { type Held, useHeldPart } from './held.ts';
import {
  type ClashLook,
  clashWords,
  placeParts,
  sessionName,
  useClashLook,
} from './moving-text.ts';
import type { Moving } from './use-moving.ts';
import style from './moving-bar.module.css';

interface BarProps {
  readonly moving: Moving;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly columns: readonly Column[];
  readonly isMonth: boolean;
}

function runStepFor(moving: Moving, columns: readonly Column[], step: Step): void {
  const held = moving.store.get();
  if (held === undefined) {
    return;
  }
  moving.step(step, moving.targetsFor(held.session, columns));
}

const stepForButton = (name: 'left' | 'earlier' | 'later' | 'right', isMonth: boolean): Step => {
  switch (name) {
    case 'left':
      return { kind: 'across', by: -1 };
    case 'right':
      return { kind: 'across', by: 1 };
    case 'earlier':
      return isMonth ? { kind: 'week', by: -1 } : { kind: 'time', by: -1 };
    case 'later':
      return isMonth ? { kind: 'week', by: 1 } : { kind: 'time', by: 1 };
  }
};

function useBarHeight(barRef: RefObject<HTMLDivElement | null>, isShown: boolean): void {
  useEffect(() => {
    if (!isShown) {
      return undefined;
    }
    const bar = barRef.current;
    const area = bar?.closest('[data-moving-area]');
    if (bar === null || !(area instanceof HTMLElement)) {
      return undefined;
    }
    const fit = () => {
      area.style.setProperty('--moving-bar', `${bar.offsetHeight}px`);
    };
    fit();
    if (typeof ResizeObserver === 'undefined') {
      return () => {
        area.style.removeProperty('--moving-bar');
      };
    }
    const sizes = new ResizeObserver(fit);
    sizes.observe(bar);
    return () => {
      sizes.disconnect();
      area.style.removeProperty('--moving-bar');
    };
  }, [barRef, isShown]);
}

function useFocusPut(putRef: RefObject<HTMLButtonElement | null>, shownKey: string): void {
  useEffect(() => {
    if (shownKey !== '') {
      putRef.current?.focus();
    }
  }, [putRef, shownKey]);
}

function useBarKeyDown(input: {
  readonly barRef: RefObject<HTMLDivElement | null>;
  readonly moving: Moving;
  readonly columns: readonly Column[];
  readonly isMonth: boolean;
  readonly isShown: boolean;
}): void {
  const { barRef, moving, columns, isMonth, isShown } = input;
  useEffect(() => {
    if (!isShown) {
      return undefined;
    }
    const bar = barRef.current;
    if (bar === null) {
      return undefined;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (isArrow(event.key)) {
        const step = stepOf(event.key, event.shiftKey, isMonth);
        if (step !== undefined) {
          event.preventDefault();
          runStepFor(moving, columns, step);
        }
        return;
      }
      if ((event.key === 'Enter' || event.key === ' ') && event.repeat) {
        event.preventDefault();
      }
    };
    bar.addEventListener('keydown', onKeyDown);
    return () => {
      bar.removeEventListener('keydown', onKeyDown);
    };
  }, [barRef, columns, isMonth, isShown, moving]);
}

function useEscapeToLeave(moving: Moving, isShown: boolean): void {
  useEffect(() => {
    if (!isShown) {
      return undefined;
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || isDialogOpen()) {
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      moving.leave();
    };
    document.addEventListener('keydown', onKeyDown, true);
    return () => {
      document.removeEventListener('keydown', onKeyDown, true);
    };
  }, [isShown, moving]);
}

interface ArrowButtonsProps {
  readonly texts: ClashLook['texts'];
  readonly isMonth: boolean;
  readonly onStep: (step: Step) => void;
}

function ArrowButtons({ texts, isMonth, onStep }: ArrowButtonsProps) {
  const upText = isMonth ? texts.weekEarlier : texts.earlier;
  const downText = isMonth ? texts.weekLater : texts.later;
  const arrows: readonly (readonly [string, string, 'left' | 'earlier' | 'later' | 'right'])[] = [
    ['←', texts.left, 'left'],
    ['↑', upText, 'earlier'],
    ['↓', downText, 'later'],
    ['→', texts.right, 'right'],
  ];
  return (
    <>
      {arrows.map(([glyph, said, name]) => (
        <button
          key={name}
          type="button"
          className={style['button']}
          aria-label={said}
          title={said}
          data-glyph={glyph}
          onClick={() => {
            onStep(stepForButton(name, isMonth));
          }}
        />
      ))}
    </>
  );
}

const barHeld = (held: Held | undefined): Held | undefined => {
  if (held === undefined) {
    return undefined;
  }
  if (held.by !== 'keys' || held.stage !== 'held') {
    return undefined;
  }
  return held;
};

const canChangeLength = (held: Held, isMonth: boolean): boolean =>
  !isMonth && held.session.appointment_option_id == null;

/** The bar of a session that is held by the keyboard. */
export function MovingBar(props: BarProps) {
  const { moving, studio, staff, sessions, columns, isMonth } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const held = useHeldPart(moving.store, barHeld);
  const shownKey = held === undefined ? '' : held.session.session_id;
  const isShown = held !== undefined;
  const barRef = useRef<HTMLDivElement>(null);
  const putRef = useRef<HTMLButtonElement>(null);
  useBarHeight(barRef, isShown);
  useFocusPut(putRef, shownKey);
  useBarKeyDown({ barRef, moving, columns, isMonth, isShown });
  useEscapeToLeave(moving, isShown);
  if (held === undefined) {
    return null;
  }
  const texts = look.texts;
  const name = sessionName(held.session, look);
  const clash = held.clash === undefined ? undefined : clashWords(held.clash, held.to, look);
  const showLength = canChangeLength(held, isMonth);
  const onStep = (step: Step) => {
    runStepFor(moving, columns, step);
  };
  return (
    <div
      ref={barRef}
      role="group"
      aria-label={texts.bar(name)}
      className={style['bar']}
      data-moving-bar=""
    >
      <p className={style['line']}>
        <strong>{name}</strong>{' '}
        {placeParts(held.to, look).map((part) => (
          <span key={part}> {part}</span>
        ))}
      </p>
      {clash !== undefined && <p className={style['clash']}>{clash}</p>}
      <div className={style['buttons']}>
        <ArrowButtons texts={texts} isMonth={isMonth} onStep={onStep} />
        {showLength && (
          <>
            <button
              type="button"
              className={style['button']}
              onClick={() => {
                onStep({ kind: 'length', by: -1 });
              }}
            >
              {texts.shorter}
            </button>
            <button
              type="button"
              className={style['button']}
              onClick={() => {
                onStep({ kind: 'length', by: 1 });
              }}
            >
              {texts.longer}
            </button>
          </>
        )}
        <button
          ref={putRef}
          type="button"
          className={`${style['button']} ${style['main']}`}
          onClick={() => {
            moving.putDown();
          }}
        >
          {texts.put}
        </button>
        <button
          type="button"
          className={style['button']}
          onClick={() => {
            moving.leave();
          }}
        >
          {texts.leave}
        </button>
      </div>
    </div>
  );
}

/** Why the server refused the last put down, until the person closes it. */
export function MovingRefusal({ moving }: { readonly moving: Moving }) {
  const text = useHeldPart(moving.refusal, (one) => one);
  const messages = useMessages();
  if (text === undefined) {
    return null;
  }
  return (
    <div role="alert" className={style['refusal']}>
      <span>{text}</span>
      <button
        type="button"
        className={style['button']}
        onClick={() => {
          moving.refusal.set(undefined);
        }}
      >
        {messages.close}
      </button>
    </div>
  );
}
