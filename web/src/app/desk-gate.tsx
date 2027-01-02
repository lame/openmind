import { useLocation } from '@tanstack/react-router';
import { lazy, type ReactNode, Suspense } from 'react';
import { useMessages } from '../i18n/context.ts';
import { useMe } from '../parts/me.ts';

/** Only a computer of the desk loads it. */
const Watched = lazy(async () => ({ default: (await import('./watched.tsx')).Watched }));
const Line = lazy(async () => {
  const { DeskLine: Part } = await import('../features/desk-computer/at-desk.tsx');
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
  const messages = useMessages();
  return isOpen || pathname === RETURN ? (
    children
  ) : (
    <Suspense fallback={<p role="status">{messages.loading}</p>}>
      <Watched>{children}</Watched>
    </Suspense>
  );
}

/**
 * Who is at the desk now, and the way out, for whoever has no menu of the staff. That one has both in
 * its own line.
 */
export function AtDesk() {
  const me = useMe();
  return me?.desk == null ? null : (
    <Suspense fallback={null}>
      <Line me={me} desk={me.desk} />
    </Suspense>
  );
}
