import { useLocation, useNavigate } from '@tanstack/react-router';
import { lazy, type ReactNode, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { useForget } from '../api/hooks.ts';
import { useWatch } from '../features/desk-computer/watch.ts';
import { cameFrom, SignIn } from '../features/sign-in/sign-in.tsx';
import { useMessages } from '../i18n/context.ts';
import { useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

const LockScreen = lazy(async () => {
  const { LockScreen: Screen } = await import('../features/desk-computer/lock-screen.tsx');
  return { default: Screen };
});
const Strip = lazy(async () => {
  const { AtDesk: Part } = await import('../features/desk-computer/at-desk.tsx');
  return { default: Part };
});

/** Here someone comes back from another service to finish coming in. */
const RETURN = '/sign-in/return';

/** On a computer of the desk, asks who is there before it shows anything. */
export function DeskGate({
  isOpen,
  children,
}: {
  /** For every other browser, and for pages that ask nobody who they are. */
  isOpen: boolean;
  children: ReactNode;
}) {
  const { pathname } = useLocation();
  return isOpen || pathname === RETURN ? children : <Watched>{children}</Watched>;
}

function Watched({ children }: { children: ReactNode }) {
  const messages = useMessages();
  const me = useMe();
  const forget = useForget();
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
  useWatch(isLeft ? undefined : me?.desk, onLeft);
  const waiting = <p role="status">{messages.loading}</p>;
  if (me === undefined) {
    return waiting;
  }
  if (me !== null && !isLeft) {
    return children;
  }
  const onIn = () => {
    setIsLeft(false);
    if (pathname === '/sign-in') {
      void navigate({ href: cameFrom(searchStr, origin), replace: true });
    }
  };
  return (
    <Suspense fallback={waiting}>
      <LockScreen onIn={onIn} signIn={<SignIn onDone={onIn} />} />
    </Suspense>
  );
}

/** Who is at the desk now, and the way out. Nothing anywhere else. */
export function AtDesk() {
  const me = useMe();
  return me?.desk == null ? null : (
    <Suspense fallback={null}>
      <Strip me={me} desk={me.desk} />
    </Suspense>
  );
}
