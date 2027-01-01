import { useEffect, useRef, useState } from 'react';
import type { Outcome, Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Button } from '../../ui/page.tsx';
import { SecondStep } from './second-step.tsx';

/** Asking for the second step, and a way to ask again after a failure. */
export interface SecondStepAsking {
  readonly outcome: Outcome<Schemas['SecondStep']> | undefined;
  readonly again: () => void;
}

/** Asks once for the second step of whoever is signed in. */
export function useSecondStep(): SecondStepAsking {
  const api = useApi();
  const [outcome, setOutcome] = useState<Outcome<Schemas['SecondStep']>>();
  const [times, setTimes] = useState(0);
  const asked = useRef<number | null>(null);
  useEffect(() => {
    if (asked.current === times) {
      return;
    }
    asked.current = times;
    void api.act('/api/v1/auth/second-step/start', {}, crypto.randomUUID()).then(setOutcome);
  }, [api, times]);
  const again = () => {
    setOutcome(undefined);
    setTimes((before) => before + 1);
  };
  return { outcome, again };
}

/** Shows the second step for whoever is signed in, once the server gave one. */
export function ShowSecond({ onDone }: { onDone: () => void }) {
  const messages = useMessages();
  const { outcome, again } = useSecondStep();
  if (outcome === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (outcome.type === 'ok') {
    return <SecondStep step={outcome.value} onDone={onDone} />;
  }
  return (
    <>
      <Failed failure={outcome} />
      <Button onPress={again}>{messages.tryAgain}</Button>
    </>
  );
}
