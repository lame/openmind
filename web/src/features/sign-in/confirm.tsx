import { type ReactNode, useCallback, useState } from 'react';
import { type Confirm, type Confirming, ConfirmProvider } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { type Me, useMe } from '../../parts/me.ts';
import { Button, Dialog, Note, Row } from '../../ui/page.tsx';
import { useSecondStep } from './again.tsx';
import { SecondStep } from './second-step.tsx';
import { SignIn } from './sign-in.tsx';

interface Asked {
  readonly needs: Confirming;
  readonly answer: (did: boolean) => void;
}

/** Asks who someone is again when an action needs it, wherever on the screen that is. */
export function AskAgain({
  toSecond,
  children,
}: {
  /** Goes to where a second step can be added. */
  toSecond: () => void;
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
            toSecond={() => {
              end(false);
              toSecond();
            }}
          />
        </Dialog>
      )}
    </ConfirmProvider>
  );
}

const isStaff = (me: Me | null | undefined): boolean =>
  (me?.roles.length ?? 0) > 0 || me?.needs_second_factor === true;

function Question({
  needs,
  onEnd,
  toSecond,
}: {
  needs: Confirming;
  onEnd: (did: boolean) => void;
  toSecond: () => void;
}) {
  const messages = useMessages();
  const me = useMe();
  const { outcome: second } = useSecondStep();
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
  return needs === 'strong' && isStaff(me) ? (
    <>
      <Note>{messages.signInPage.needsSecond}</Note>
      <Row>
        <Button onPress={toSecond}>{messages.signInPage.addSecond}</Button>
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
