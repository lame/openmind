import { Link } from '@tanstack/react-router';
import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { NotNow } from '../../parts/outages.tsx';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Button, Page } from '../../ui/page.tsx';
import { useCleanAddress } from './clean-address.ts';
import { StripeForm } from './stripe-form.tsx';

/** What a bank says of the card when it sends the person back. */
const backFromBank = (search: string): 'saved' | 'refused' | null => {
  const said = new URLSearchParams(search).get('redirect_status');
  return said === null ? null : said === 'succeeded' ? 'saved' : 'refused';
};

/** Saves a card without paying now. */
export function SaveCardPage({ studioId, search }: { studioId: string; search: string }) {
  const texts = useMessages().payPage;
  const [came] = useState(() => backFromBank(search));
  const [isSent, setIsSent] = useState(came === 'saved');
  useCleanAddress();
  return (
    <Page title={texts.saveTitle}>
      {isSent ? (
        <Saved studioId={studioId} />
      ) : (
        <>
          {came === 'refused' && <Alert>{texts.notSaved}</Alert>}
          <FillIn studioId={studioId} onSent={setIsSent} />
        </>
      )}
      <Link to="/account">{texts.toAccount}</Link>
    </Page>
  );
}

function FillIn({ studioId, onSent }: { studioId: string; onSent: (isTaken: boolean) => void }) {
  const { payPage: texts, outages } = useMessages();
  const reading = useRead('/api/v1/payment-methods/form', { studio_id: studioId });
  // Each answer is a new form. The one that is being filled in has to stay.
  const [first, setFirst] = useState<Schemas['SaveCardForm'] | null>(null);
  const { outcome } = reading;
  if (first === null && outcome?.type === 'ok') {
    setFirst(outcome.value);
  }
  return (
    <>
      <p>{texts.keepsCard}</p>
      {first === null ? (
        <>
          <NotNow what="cards">{outages.save}</NotNow>
          <Shown reading={reading}>{() => null}</Shown>
        </>
      ) : (
        <StripeForm
          publicKey={first.public_key}
          clientSecret={first.client_secret}
          goal="save"
          isTryOut={first.is_try_out}
          back={`/pay/card/${studioId}`}
          submit={texts.save}
          onSent={onSent}
        />
      )}
    </>
  );
}

/** It is saved once the server found it, and not before. */
function Saved({ studioId }: { studioId: string }) {
  const messages = useMessages();
  const { act, busy, failure } = useAct('/api/v1/payment-methods/check');
  const [found, setFound] = useState<boolean | null>(null);
  const check = async () => {
    const outcome = await act({ studio_id: studioId });
    if (outcome.type === 'ok') {
      setFound(outcome.value.items.length > 0);
    }
  };
  const latest = useRef(check);
  useEffect(() => {
    void latest.current();
  }, []);
  if (found === true) {
    return <p role="status">{messages.payPage.saved}</p>;
  }
  if (busy || (found === null && failure === undefined)) {
    return <p role="status">{messages.loading}</p>;
  }
  return (
    <>
      {failure === undefined ? (
        <p role="status">{messages.payPage.notThereYet}</p>
      ) : (
        <Failed failure={failure} />
      )}
      <Button onPress={() => void check()}>{messages.tryAgain}</Button>
    </>
  );
}
