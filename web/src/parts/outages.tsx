import { useEffect, useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useAside } from '../api/hooks.ts';
import { momentText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { useAgainWhile } from './again-while.ts';
import style from './outages.module.css';

type Outage = Schemas['Outage'];

/** What does not work now. It is asked for again while something is down, or while someone waits. */
function useOutages(isWaiting: boolean): readonly Outage[] {
  const { outcome, again } = useAside(true, '/api/v1/outages');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  useAgainWhile(isWaiting || items.length > 0, again);
  return items;
}

/** True for so many minutes. A page that someone left open asks for nothing after that. */
function useFor(minutes: number): boolean {
  const [isOver, setIsOver] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => {
      setIsOver(true);
    }, minutes * 60_000);
    return () => {
      clearTimeout(timer);
    };
  }, [minutes]);
  return minutes > 0 && !isOver;
}

/**
 * Said to a client where it stands in their way. The empty line is there from the start, so that a
 * screen reader hears what comes into it.
 */
export function NotNow({
  what,
  minutes = 0,
  children,
}: {
  what: Outage['what'];
  /** For how long they wait here for something, so that it may only now turn out to be down. */
  minutes?: number;
  children: string;
}) {
  const isDown = useOutages(useFor(minutes)).some((one) => one.what === what);
  return <div aria-live="polite">{isDown && <p className={style['line']}>{children}</p>}</div>;
}

/** All that is down, for the staff, on every page. */
export function OutagesAtWork() {
  const texts = useMessages().outagesAtWork;
  const language = useLanguage();
  const items = useOutages(false);
  return (
    <div aria-live="polite">
      {items.map(({ what, since }) => (
        <p key={what} className={style['line']}>
          {texts[what](momentText(since, language))}
        </p>
      ))}
    </div>
  );
}
