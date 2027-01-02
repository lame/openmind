import { useLocation, useNavigate } from '@tanstack/react-router';
import { type ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { useApi } from '../api/context.ts';
import { readEarly, useForget } from '../api/hooks.ts';
import { LockScreen } from '../features/desk-computer/lock-screen.tsx';
import { useWatch } from '../features/desk-computer/watch.ts';
import { cameFrom, SignIn } from '../features/sign-in/sign-in.tsx';
import { useMessages } from '../i18n/context.ts';
import { startOf } from '../parts/destinations.ts';
import { useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

/** Who was the last to be there. Whoever comes in next does not go on where someone else stopped. */
function useLastAtIt(me: ReturnType<typeof useMe>): string | undefined {
  const [last, setLast] = useState<string>();
  if (me != null && me.person_id !== last) {
    setLast(me.person_id);
  }
  return last;
}

/** Shows a page on a computer of the desk only to someone who came in, and while they are there. */
export function Watched({ children }: { children: ReactNode }) {
  const messages = useMessages();
  const me = useMe();
  const forget = useForget();
  const api = useApi();
  const queries = useQueryClient();
  const { pathname, searchStr } = useLocation();
  const navigate = useNavigate();
  const { origin } = usePlatform();
  // The server says when nobody was here for long. Without a connection this is all that hides it.
  const [isLeft, setIsLeft] = useState(false);
  const onLeft = useCallback(() => {
    setIsLeft(true);
    forget();
  }, [forget]);
  // Someone may have come in, or all may have closed again, in another tab.
  const who = me == null ? null : `${me.person_id} ${String(me.desk?.full)}`;
  const before = useRef(who);
  useEffect(() => {
    if (before.current !== who) {
      const wasSomeone = before.current !== null;
      before.current = who;
      if (wasSomeone) {
        forget();
      }
    }
  }, [who, forget]);
  const atIt = useLastAtIt(isLeft ? null : me);
  useWatch(isLeft ? undefined : me?.desk, onLeft);
  const waiting = <p role="status">{messages.loading}</p>;
  if (me === undefined) {
    return waiting;
  }
  if (me !== null && !isLeft) {
    return children;
  }
  const goOn = async () => {
    const wanted = pathname === '/sign-in' ? cameFrom(searchStr, origin) : pathname;
    const now = await readEarly({ api, queries }, '/api/v1/me');
    const next = now.type === 'ok' ? now.value : null;
    const isOther = atIt !== undefined && next !== null && next.person_id !== atIt;
    if (wanted === '/' || (isOther && pathname !== '/sign-in')) {
      // Whoever works here begins at their own page, as after signing in anywhere else.
      await navigate({ to: startOf(next), replace: true });
    } else if (pathname === '/sign-in') {
      await navigate({ href: wanted, replace: true });
    }
  };
  const onIn = () => {
    setIsLeft(false);
    void goOn();
  };
  return <LockScreen onIn={onIn} signIn={<SignIn onDone={onIn} />} />;
}
