import { type RefObject, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import type { OpenRobotCheck, RobotAsk, RobotWidget } from '../platform/robot-check.ts';
import { Alert } from '../ui/page.tsx';
import type { Drawn } from './look.ts';

type Shown = Schemas['BoxShown'];

export interface RobotState {
  readonly isNeeded: boolean;
  readonly answer: string | null;
  readonly first: boolean;
  readonly failed: boolean;
  readonly place: RefObject<HTMLDivElement | null>;
  readonly again: () => void;
  readonly askFirst: () => void;
}

interface Inside {
  readonly key: string | null;
  readonly answer: string | null;
  readonly first: boolean;
  readonly failed: boolean;
}

const NONE: Inside = { key: null, answer: null, first: false, failed: false };

function baseOf(before: Inside, key: string | null): Inside {
  return before.key === key ? before : NONE;
}

function answered(before: Inside, key: string, answer: string | null): Inside {
  const base = baseOf(before, key);
  // One that failed tries again by itself, and may have worked after all.
  return answer === null ? { ...base, key, answer } : { key, answer, first: false, failed: false };
}

function broke(before: Inside, key: string): Inside {
  return { ...baseOf(before, key), key, answer: null, failed: true };
}

function waited(before: Inside, key: string): Inside {
  return { ...baseOf(before, key), key, first: true };
}

interface Changes {
  readonly onAnswer: (answer: string | null) => void;
  readonly onFailed: () => void;
  readonly onWidget: (widget: RobotWidget | null) => void;
}

interface Opening {
  readonly robots: OpenRobotCheck;
  readonly isTryOut: boolean;
  readonly siteKey: string;
  readonly language: string;
  readonly isDark: boolean;
  readonly spot: HTMLElement;
  readonly changes: Changes;
}

/** Closes the widget that comes too late, as the form of Stripe does. */
function attach({
  robots,
  isTryOut,
  siteKey,
  language,
  isDark,
  spot,
  changes,
}: Opening): () => void {
  let isGone = false;
  let made: RobotWidget | null = null;
  const ask: RobotAsk = {
    siteKey,
    place: spot,
    language,
    isDark,
    onAnswer: (answer) => {
      if (!isGone) {
        changes.onAnswer(answer);
      }
    },
    onFailed: () => {
      if (!isGone) {
        changes.onFailed();
      }
    },
  };
  const fail = () => {
    if (!isGone) {
      changes.onFailed();
    }
  };
  void robots(ask, isTryOut).then((widget) => {
    made = widget;
    if (isGone) {
      widget?.close();
    } else if (widget === null) {
      changes.onFailed();
    } else {
      changes.onWidget(widget);
    }
  }, fail);
  return () => {
    isGone = true;
    made?.close();
    changes.onWidget(null);
    spot.remove();
  };
}

const prefersDark = (): boolean =>
  typeof window.matchMedia === 'function' &&
  window.matchMedia('(prefers-color-scheme: dark)').matches;

export function useRobotCheck(
  shown: Shown,
  look: Drawn | undefined,
  robots: OpenRobotCheck,
): RobotState {
  const siteKey = shown.robot_check ?? null;
  const language = useLanguage();
  const key = siteKey === null ? null : `${siteKey}\n${language}`;
  const isDark = look === undefined ? prefersDark() : look.css['color-scheme'] === 'dark';
  const latest = useRef({ isDark });
  useEffect(() => {
    latest.current = { isDark };
  });
  const [state, setState] = useState<Inside>(NONE);
  const current = baseOf(state, key);
  const place = useRef<HTMLDivElement>(null);
  const widget = useRef<RobotWidget | null>(null);
  useEffect(() => {
    if (siteKey === null || key === null) {
      return undefined;
    }
    const spot = document.createElement('div');
    place.current?.append(spot);
    const changes: Changes = {
      onAnswer: (next) => {
        setState((before) => answered(before, key, next));
      },
      onFailed: () => {
        setState((before) => broke(before, key));
      },
      onWidget: (opened) => {
        widget.current = opened;
      },
    };
    const opening = {
      robots,
      isTryOut: shown.is_try_out,
      siteKey,
      language,
      isDark: latest.current.isDark,
      spot,
      changes,
    };
    return attach(opening);
  }, [robots, siteKey, language, key, shown.is_try_out]);
  const again = () => {
    if (key !== null) {
      setState((before) => answered(before, key, null));
    }
    widget.current?.again();
  };
  const askFirst = () => {
    if (key !== null) {
      setState((before) => waited(before, key));
    }
  };
  return {
    isNeeded: siteKey !== null,
    answer: current.answer,
    first: current.first,
    failed: current.failed,
    place,
    again,
    askFirst,
  };
}

export function RobotCheck({ robot }: { robot: RobotState }) {
  const texts = useMessages().payPage;
  const { isNeeded, failed, first, place } = robot;
  if (!isNeeded) {
    return null;
  }
  return (
    <>
      <p>{texts.boxRobot}</p>
      <div ref={place} />
      {failed && <Alert>{texts.boxNoRobot}</Alert>}
      {first && <Alert>{texts.boxRobotFirst}</Alert>}
    </>
  );
}
