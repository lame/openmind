import { Link, useLocation } from '@tanstack/react-router';
import type { ReactNode } from 'react';
import type { Failure } from '../api/client.ts';
import type { Reading } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Button, Onward } from '../ui/page.tsx';
import { Failed } from './form.tsx';

const isNotFound = (failure: Failure): boolean =>
  failure.type === 'problem' && failure.problem.code === 'not_found';
const isSignedOut = (failure: Failure): boolean =>
  failure.type === 'problem' && failure.problem.code === 'needs_sign_in';

/** For whoever came by a link in an email. They come back here. */
function ToSignIn() {
  const messages = useMessages();
  const { href } = useLocation();
  return (
    <Onward>
      <Link to="/sign-in" search={{ to: href }}>
        {messages.signIn}
      </Link>
    </Onward>
  );
}

/** What was read, or why it is not there yet. */
export function Shown<T>({
  reading,
  isQuiet = false,
  missing,
  children,
}: {
  reading: Reading<T>;
  /** For what is often empty: nothing is shown until it is there. */
  isQuiet?: boolean;
  /** Instead of a fault, when it is not there for the reader. */
  missing?: ReactNode;
  children: (value: T) => ReactNode;
}) {
  const messages = useMessages();
  const { outcome, again } = reading;
  if (outcome === undefined) {
    return isQuiet ? null : <p role="status">{messages.loading}</p>;
  }
  if (outcome.type === 'ok') {
    return children(outcome.value);
  }
  if (missing !== undefined && isNotFound(outcome)) {
    return missing;
  }
  return (
    <>
      <Failed failure={outcome} />
      {isSignedOut(outcome) ? <ToSignIn /> : <Button onPress={again}>{messages.tryAgain}</Button>}
    </>
  );
}
