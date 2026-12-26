import { Link } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Page } from '../../ui/page.tsx';
import { StripeForm } from './stripe-form.tsx';

/** What a bank adds to the address when it sends the person back. */
const CAME_BACK = 'setup_intent';

/** Saves a card without paying now. */
export function SaveCardPage({ studioId, search }: { studioId: string; search: string }) {
  const texts = useMessages().payPage;
  const [isSent, setIsSent] = useState(() => new URLSearchParams(search).has(CAME_BACK));
  return (
    <Page title={texts.saveTitle}>
      {isSent ? (
        <Saved studioId={studioId} />
      ) : (
        <FillIn
          studioId={studioId}
          onSent={() => {
            setIsSent(true);
          }}
        />
      )}
      <Link to="/account">{texts.toAccount}</Link>
    </Page>
  );
}

function FillIn({ studioId, onSent }: { studioId: string; onSent: () => void }) {
  const texts = useMessages().payPage;
  const reading = useRead('/api/v1/payment-methods/form', {
    studio_id: studioId,
  });
  // Each answer is a new form. The one that is being filled in has to stay.
  const [first, setFirst] = useState<{
    client_secret: string;
    public_key: string;
  } | null>(null);
  const { outcome } = reading;
  if (first === null && outcome?.type === 'ok') {
    setFirst(outcome.value);
  }
  return (
    <>
      <p>{texts.keepsCard}</p>
      {first === null ? (
        <Shown reading={reading}>{() => null}</Shown>
      ) : (
        <StripeForm
          publicKey={first.public_key}
          clientSecret={first.client_secret}
          goal="save"
          back={`/pay/card/${studioId}`}
          submit={texts.save}
          onSent={onSent}
        />
      )}
    </>
  );
}

function Saved({ studioId }: { studioId: string }) {
  const messages = useMessages();
  const { act, busy, failure } = useAct('/api/v1/payment-methods/check');
  const latest = useRef(act);
  useEffect(() => {
    void latest.current({ studio_id: studioId });
  }, [studioId]);
  return failure === undefined ? (
    <p role="status">{busy ? messages.loading : messages.payPage.saved}</p>
  ) : (
    <Failed failure={failure} />
  );
}
