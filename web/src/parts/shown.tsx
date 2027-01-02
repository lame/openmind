import { Link, useLocation } from '@tanstack/react-router';
import { type ReactNode, useContext } from 'react';
import type { Failure } from '../api/client.ts';
import { Confirmation, needed, type Reading } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Button, Note, Onward } from '../ui/page.tsx';
import { Failed } from './form.tsx';
import { isDeskOnly, useMe } from './me.ts';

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

/** At the front desk, with a PIN alone, what the work there does not need is closed. */
function Closed({ again }: { again: () => void }) {
  const messages = useMessages();
  const confirm = useContext(Confirmation);
  const openAll = async () => {
    if (await confirm('strong')) {
      again();
    }
  };
  return (
    <>
      <Note>{messages.notAtDesk}</Note>
      <Button onPress={() => void openAll()}>{messages.openAll}</Button>
    </>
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
  return <NotShown failure={outcome} again={again} />;
}

function NotShown({ failure, again }: { failure: Failure; again: () => void }) {
  const messages = useMessages();
  const isAtDesk = isDeskOnly(useMe());
  return isAtDesk && needed(failure) === 'strong' ? (
    <Closed again={again} />
  ) : (
    <>
      <Failed failure={failure} />
      {isSignedOut(failure) ? <ToSignIn /> : <Button onPress={again}>{messages.tryAgain}</Button>}
    </>
  );
}
