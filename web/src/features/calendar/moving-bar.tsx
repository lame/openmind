import { type RefObject, useEffect, useRef } from 'react';
import { isArrow } from '../../domain/arrows.ts';
import { type Step, stepOf } from '../../domain/moving.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { isDialogOpen } from '../../ui/page.tsx';
import type { Column, Session, StaffLine } from './columns.ts';
import { type Held, type Lifted, useHeldPart } from './held.ts';
import type { Mover } from './mover.ts';
import { clashWords, placeParts, sessionName, useClashLook } from './moving-text.ts';
import type { Moving } from './use-moving.ts';
import { outsideHoursWords, useTeacherHours } from './use-teacher-hours.ts';
import style from './moving-bar.module.css';

interface BarProps {
  readonly moving: Mover;
  readonly columns: readonly Column[];
  readonly isMonth: boolean;
  readonly nameOf: (held: Lifted) => string;
  readonly partsOf: (held: Lifted) => readonly string[];
  readonly clashOf: (held: Lifted) => string | undefined;
  readonly canLengthen: (held: Lifted) => boolean;
}

function runStepFor(moving: Mover, columns: readonly Column[], step: Step): void {
  moving.step(step, moving.targetsFor(columns));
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
  readonly moving: Mover;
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

function useEscapeToLeave(moving: Mover, isShown: boolean): void {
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
  readonly texts: Messages['calendarPage']['moving'];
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

const barHeld = (held: Lifted | undefined): Lifted | undefined => {
  if (held === undefined) {
    return undefined;
  }
  if (held.by !== 'keys' || held.stage !== 'held') {
    return undefined;
  }
  return held;
};

/** The bar of what is held by the keyboard. */
export function MovingBar(props: BarProps) {
  const { moving, columns, isMonth, nameOf, partsOf, clashOf, canLengthen } = props;
  const texts = useMessages().calendarPage.moving;
  const held = useHeldPart(moving.store, barHeld);
  const shownKey = held === undefined ? '' : held.id;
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
  const name = nameOf(held);
  const clash = clashOf(held);
  const showLength = !isMonth && canLengthen(held);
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
        {partsOf(held).map((part) => (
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

interface SessionBarProps {
  readonly moving: Moving;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly columns: readonly Column[];
  readonly isMonth: boolean;
}

const barTeacher = (held: Held | undefined): string | null => {
  if (held?.by !== 'keys' || held.stage !== 'held' || held.session.appointment_option_id == null) {
    return null;
  }
  return held.to.who;
};

/** The bar of a session that is held by the keyboard. */
export function SessionMovingBar(props: SessionBarProps) {
  const { moving, studio, staff, sessions, columns, isMonth } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const who = useHeldPart(moving.store, barTeacher);
  const lines = useTeacherHours(studio, who);
  // What is held may be of another week than the one that is shown.
  const sessionOf = ({ id }: Lifted): Session | undefined => {
    const held = moving.store.get();
    return held?.id === id ? held.session : sessions.find((one) => one.session_id === id);
  };
  return (
    <MovingBar
      moving={moving}
      columns={columns}
      isMonth={isMonth}
      nameOf={(held) => {
        const session = sessionOf(held);
        return session === undefined ? '' : sessionName(session, look);
      }}
      partsOf={(held) => placeParts(held.to, look)}
      clashOf={(held) => {
        if (held.clash !== undefined) {
          return clashWords(held.clash, held.to, look);
        }
        const session = sessionOf(held);
        if (session?.appointment_option_id == null) {
          return undefined;
        }
        return outsideHoursWords({ lines, spot: held.to, staff, texts: look.texts });
      }}
      canLengthen={(held) => {
        const session = sessionOf(held);
        return session !== undefined && session.appointment_option_id == null;
      }}
    />
  );
}

/** Why the server refused the last put down, until the person closes it. */
export function MovingRefusal({ moving }: { readonly moving: Mover }) {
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
