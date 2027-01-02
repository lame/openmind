import { useEffect, useRef, useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import type { Session, StaffLine } from './columns.ts';
import { type DoneMove, useHeldPart } from './held.ts';
import {
  type ClashLook,
  doneSummary,
  emailWords,
  undoneWords,
  useClashLook,
} from './moving-text.ts';
import type { Moving } from './use-moving.ts';
import style from './undo-line.module.css';

const WAIT_MS = 60_000;
const SHORT_MS = 12_000;

interface UndoProps {
  readonly moving: Moving;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
}

function LineShown({
  done,
  moving,
  look,
}: {
  readonly done: DoneMove;
  readonly moving: Moving;
  readonly look: ClashLook;
}) {
  const messages = useMessages();
  const [isOver, setOver] = useState(false);
  const [hasFocus, setFocus] = useState(false);
  const line = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onFocusIn = () => {
      setFocus(line.current?.contains(document.activeElement) === true);
    };
    document.addEventListener('focusin', onFocusIn);
    return () => {
      document.removeEventListener('focusin', onFocusIn);
    };
  }, []);
  const [isExpired, setExpired] = useState(false);
  const isWaiting = done.undone === undefined && done.emailState === 'wait';
  useEffect(() => {
    const timer = setTimeout(
      () => {
        setExpired(true);
      },
      isWaiting ? WAIT_MS : SHORT_MS,
    );
    return () => {
      clearTimeout(timer);
    };
  }, [done.key, isWaiting, moving]);
  useEffect(() => {
    if (!isExpired) {
      return;
    }
    if (!isOver && !hasFocus) {
      moving.dismissDone(done.key);
    } else if (isWaiting) {
      moving.emailsSent(done.key);
    }
  }, [isExpired, isOver, hasFocus, isWaiting, done.key, moving]);
  const summary = doneSummary(done, look);
  const email = emailWords(done, look.texts);
  const undone = done.undone === undefined ? undefined : undoneWords(done.undone, look.texts);
  const words = undone === undefined ? [summary, email].filter((one) => one !== '') : [undone];
  return (
    <div
      ref={line}
      role="group"
      aria-label={summary}
      className={style['line']}
      onPointerEnter={() => {
        setOver(true);
      }}
      onPointerLeave={() => {
        setOver(false);
      }}
    >
      <p className={style['words']}>
        {words.map((one, place) => (
          <span key={one}>{place === 0 ? one : ` ${one}`}</span>
        ))}
      </p>
      <div className={style['buttons']}>
        {done.undone === undefined && (
          <button
            type="button"
            className={`${style['button']} ${style['main']}`}
            aria-busy={done.isUndoing || undefined}
            aria-disabled={done.isUndoing || undefined}
            onClick={() => {
              moving.undo();
            }}
          >
            {look.texts.undo}
          </button>
        )}
        <button
          type="button"
          className={`${style['button']} ${style['close']}`}
          aria-label={messages.close}
          title={messages.close}
          onClick={() => {
            moving.dismissDone(done.key);
          }}
        >
          <span aria-hidden="true">×</span>
        </button>
      </div>
    </div>
  );
}

/** What went through, with a way to put it back for a little while. */
export function UndoLine(props: UndoProps) {
  const { moving, studio, staff, sessions } = props;
  const look = useClashLook({ moving, studio, staff, sessions });
  const done = useHeldPart(moving.done, (one) => one);
  if (done === undefined) {
    return null;
  }
  const key = `${String(done.key)}-${done.undone ?? 'done'}`;
  return <LineShown key={key} done={done} moving={moving} look={look} />;
}
