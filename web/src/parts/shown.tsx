import type { ReactNode } from 'react';
import type { Reading } from '../api/hooks.ts';
import { useMessages } from '../i18n/context.ts';
import { Button } from '../ui/page.tsx';
import { Failed } from './form.tsx';

/** What was read, or why it is not there yet. */
export function Shown<T>({
  reading,
  isQuiet = false,
  children,
}: {
  reading: Reading<T>;
  /** For what is often empty: nothing is shown until it is there. */
  isQuiet?: boolean;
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
  return (
    <>
      <Failed failure={outcome} />
      <Button onPress={again}>{messages.tryAgain}</Button>
    </>
  );
}
