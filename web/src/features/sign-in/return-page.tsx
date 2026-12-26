import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Page } from '../../ui/page.tsx';
import { SecondStep } from './second-step.tsx';
import { KEPT, NameStep } from './sign-in.tsx';

/** Where another service sends people back to. */
export function ReturnPage({
  state,
  code,
  onRead,
  onDone,
  onStartOver,
}: {
  state: string;
  code: string;
  /** Takes them out of the address. */
  onRead: () => void;
  onDone: () => void;
  onStartOver: () => void;
}) {
  const texts = useMessages().signInPage;
  const { kept } = usePlatform();
  const finishing = useAct('/api/v1/auth/outside/finish');
  const [step, setStep] = useState<Schemas['SecondStep'] | 'lost' | 'name' | null>(null);
  const isStarted = useRef(false);

  const finish = async () => {
    const browser_secret = kept.take(KEPT);
    if (browser_secret === null || code === '') {
      setStep('lost');
      return;
    }
    const input = { challenge_id: state, browser_secret, code, client: 'web' } as const;
    const outcome = await finishing.act(input);
    if (outcome.type !== 'ok') {
      return;
    }
    if (outcome.value.type === 'second_step') {
      setStep(outcome.value);
    } else if (outcome.value.needs_name) {
      setStep('name');
    } else {
      onDone();
    }
  };
  useEffect(() => {
    // The code works once, so an effect that runs twice must not send it twice.
    if (!isStarted.current) {
      isStarted.current = true;
      onRead();
      void finish();
    }
  });

  const again = <Button onPress={onStartOver}>{texts.startOver}</Button>;
  if (step === 'lost' || finishing.failure !== undefined) {
    return (
      <Page title={texts.title}>
        <Failed failure={finishing.failure} />
        {step === 'lost' && <Alert>{texts.returnFailed}</Alert>}
        {again}
      </Page>
    );
  }
  return (
    <Page title={texts.title}>
      {step === null && <p role="status">{texts.returning}</p>}
      {step === 'name' && <NameStep onDone={onDone} />}
      {step !== null && step !== 'name' && <SecondStep step={step} onDone={onDone} more={again} />}
    </Page>
  );
}
