import { type ReactNode, useCallback, useEffect, useRef, useState } from 'react';
import type { Outcome, Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { type Confirm, type Confirming, ConfirmProvider } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { useMe } from '../../parts/me.ts';
import { Button, Dialog, Note, Row } from '../../ui/page.tsx';
import { SecondStep } from './second-step.tsx';
import { SignIn } from './sign-in.tsx';

interface Asked {
  readonly needs: Confirming;
  readonly answer: (did: boolean) => void;
}

/** Asks who someone is again when an action needs it, wherever on the screen that is. */
export function AskAgain({
  toAccount,
  children,
}: {
  /** Goes to where a second step can be added. */
  toAccount: () => void;
  children: ReactNode;
}) {
  const texts = useMessages().signInPage;
  const [asked, setAsked] = useState<Asked | null>(null);
  const confirm = useCallback<Confirm>(
    (needs) =>
      new Promise((answer) => {
        setAsked({ needs, answer });
      }),
    [],
  );
  const end = (did: boolean) => {
    asked?.answer(did);
    setAsked(null);
  };
  return (
    <ConfirmProvider value={confirm}>
      {children}
      {asked !== null && (
        <Dialog
          title={texts.confirmTitle}
          onClose={() => {
            end(false);
          }}
        >
          <Question
            needs={asked.needs}
            onEnd={end}
            toAccount={() => {
              end(false);
              toAccount();
            }}
          />
        </Dialog>
      )}
    </ConfirmProvider>
  );
}

/** Asks once for the second step of whoever is signed in. */
function useSecondStep(): Outcome<Schemas['SecondStep']> | undefined {
  const api = useApi();
  const [outcome, setOutcome] = useState<Outcome<Schemas['SecondStep']>>();
  const isAsked = useRef(false);
  useEffect(() => {
    if (!isAsked.current) {
      isAsked.current = true;
      void api.act('/api/v1/auth/second-step/start', {}, crypto.randomUUID()).then(setOutcome);
    }
  }, [api]);
  return outcome;
}

function Question({
  needs,
  onEnd,
  toAccount,
}: {
  needs: Confirming;
  onEnd: (did: boolean) => void;
  toAccount: () => void;
}) {
  const messages = useMessages();
  const me = useMe();
  const second = useSecondStep();
  const did = () => {
    onEnd(true);
  };
  const cancel = (
    <Button
      quiet
      onPress={() => {
        onEnd(false);
      }}
    >
      {messages.cancel}
    </Button>
  );
  if (second === undefined || me === undefined) {
    return <p role="status">{messages.loading}</p>;
  }
  if (second.type === 'ok') {
    return (
      <>
        <p>{messages.signInPage.confirmWhy}</p>
        <SecondStep step={second.value} onDone={did} more={cancel} />
      </>
    );
  }
  if (second.type === 'offline' || second.problem.code !== 'not_found') {
    return (
      <>
        <Failed failure={second} />
        {cancel}
      </>
    );
  }
  // They have no second step. That is enough for a client, and never for staff.
  const isStaff = (me?.roles.length ?? 0) > 0;
  return needs === 'strong' && isStaff ? (
    <>
      <Note>{messages.signInPage.needsSecond}</Note>
      <Row>
        <Button onPress={toAccount}>{messages.signInPage.addSecond}</Button>
        {cancel}
      </Row>
    </>
  ) : (
    <>
      <p>{messages.signInPage.confirmWhy}</p>
      <SignIn onDone={did} />
      {cancel}
    </>
  );
}
