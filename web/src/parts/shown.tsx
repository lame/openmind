import type { ReactNode } from 'react';
import type { Failure } from '../api/client.ts';
import type { Reading } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Button } from '../ui/page.tsx';
import { Failed } from './form.tsx';

const isNotFound = (failure: Failure): boolean =>
  failure.type === 'problem' && failure.problem.code === 'not_found';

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
      <Button onPress={again}>{messages.tryAgain}</Button>
    </>
  );
}
