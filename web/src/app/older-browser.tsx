import { useMessages } from '../i18n/context.ts';
import { useState } from 'react';
import { useAct } from '../api/hooks.ts';
import { Failed } from '../parts/form.tsx';
import { Button, Page } from '../ui/page.tsx';

function HowToUpdate() {
  const messages = useMessages();
  return (
    <>
      <ul>
        {messages.oldHow.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ul>
      <p>{messages.oldThen}</p>
    </>
  );
}

/** The server tells a browser that it refuses nothing more, so not either whether anyone is signed in. */
function LeaveHere() {
  const messages = useMessages();
  const leaving = useAct('/api/v1/auth/sign-out');
  const [isOut, setIsOut] = useState(false);
  const leave = async () => {
    const outcome = await leaving.act({});
    if (
      outcome.type === 'ok' ||
      (outcome.type === 'problem' && outcome.problem.code === 'needs_sign_in')
    ) {
      setIsOut(true);
    }
  };
  if (isOut) {
    return <p role="status">{messages.oldLeft}</p>;
  }
  return (
    <>
      <Button quiet busy={leaving.busy} onPress={() => void leave()}>
        {messages.oldLeave}
      </Button>
      <Failed failure={leaving.failure} />
    </>
  );
}

/**
 * Shown to a browser that is refused, because a quantum computer could open its connection later.
 * Nothing else is, so nothing can be typed.
 */
export function OlderBrowserPage() {
  const messages = useMessages();
  return (
    <Page title={messages.oldTitle}>
      <p>{messages.oldWhy}</p>
      <HowToUpdate />
      <p>{messages.oldStaff}</p>
      <LeaveHere />
    </Page>
  );
}

/** Stands above every page of a browser that may go on. */
export function OlderBrowserLine() {
  const messages = useMessages();
  return (
    <aside aria-label={messages.oldTitle}>
      <p>{messages.oldWarning}</p>
      <details>
        <summary>{messages.oldHowTitle}</summary>
        <HowToUpdate />
      </details>
    </aside>
  );
}
