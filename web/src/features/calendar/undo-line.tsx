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

interface LineOfDoneProps {
  readonly words: readonly string[];
  readonly label: string;
  readonly isWaiting: boolean;
  readonly canUndo: boolean;
  readonly isUndoing: boolean;
  readonly undoText: string;
  readonly onUndo: () => void;
  readonly onDismiss: () => void;
  readonly onWaited: () => void;
}

/** A line that says what went through, with a way to put it back for a little while. */
export function LineOfDone(props: LineOfDoneProps) {
  const { words, label, isWaiting, canUndo, isUndoing, undoText, onUndo, onDismiss, onWaited } =
    props;
  const messages = useMessages();
  const [isOver, setOver] = useState(false);
  const [hasFocus, setFocus] = useState(false);
  const line = useRef<HTMLDivElement>(null);
  const latest = useRef({ onDismiss, onWaited });
  useEffect(() => {
    latest.current = { onDismiss, onWaited };
  });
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
  }, [isWaiting]);
  useEffect(() => {
    if (!isExpired) {
      return;
    }
    if (!isOver && !hasFocus) {
      latest.current.onDismiss();
    } else if (isWaiting) {
      latest.current.onWaited();
    }
  }, [isExpired, isOver, hasFocus, isWaiting]);
  return (
    <div
      ref={line}
      role="group"
      aria-label={label}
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
        {canUndo && (
          <button
            type="button"
            className={`${style['button']} ${style['main']}`}
            aria-busy={isUndoing || undefined}
            aria-disabled={isUndoing || undefined}
            onClick={onUndo}
          >
            {undoText}
          </button>
        )}
        <button
          type="button"
          className={`${style['button']} ${style['close']}`}
          aria-label={messages.close}
          title={messages.close}
          onClick={onDismiss}
        >
          <span aria-hidden="true">×</span>
        </button>
      </div>
    </div>
  );
}

interface DoneLineProps {
  readonly done: DoneMove;
  readonly moving: Moving;
  readonly look: ClashLook;
}

function DoneLine({ done, moving, look }: DoneLineProps) {
  const summary = doneSummary(done, look);
  const email = emailWords(done, look.texts);
  const undone = done.undone === undefined ? undefined : undoneWords(done.undone, look.texts);
  const words = undone === undefined ? [summary, email].filter((one) => one !== '') : [undone];
  return (
    <LineOfDone
      words={words}
      label={summary}
      isWaiting={done.undone === undefined && done.emailState === 'wait'}
      canUndo={done.undone === undefined}
      isUndoing={done.isUndoing}
      undoText={look.texts.undo}
      onUndo={() => {
        moving.undo();
      }}
      onDismiss={() => {
        moving.dismissDone(done.key);
      }}
      onWaited={() => {
        moving.emailsSent(done.key);
      }}
    />
  );
}

interface UndoProps {
  readonly moving: Moving;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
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
  return <DoneLine key={key} done={done} moving={moving} look={look} />;
}
