import { useEffect, useEffectEvent, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button } from '../../ui/page.tsx';

type Started = Schemas['PasskeySignInStarted'];

/** What the server asks a passkey for is good for ten minutes. */
const OFFER_AGAIN_MS = 9 * 60_000;

/**
 * Offers a passkey in the field for the email address, as long as nothing else asks for one. A
 * browser has one question at a time, and some let the newer one win.
 */
function useOffer(
  isWanted: boolean,
  onUsed: (started: Started, proof: Schemas['PasskeyProof']) => void,
) {
  const api = useApi();
  const { passkeys } = usePlatform();
  const [times, setTimes] = useState(0);
  const used = useEffectEvent(onUsed);
  useEffect(() => {
    if (!isWanted) {
      return undefined;
    }
    const over = new AbortController();
    const isOver = () => over.signal.aborted;
    const offer = async () => {
      if (!(await passkeys.canOffer()) || isOver()) {
        return;
      }
      // Nobody asked for it, so nothing is said if it does not work. The button still does.
      const started = await api.act('/api/v1/auth/passkey/start', {}, crypto.randomUUID());
      if (started.type !== 'ok' || isOver()) {
        return;
      }
      const proof = await passkeys.offer(started.value.passkey, over.signal);
      if (proof !== null && !isOver()) {
        used(started.value, proof);
      }
    };
    void offer();
    const again = setTimeout(() => {
      setTimes((before) => before + 1);
    }, OFFER_AGAIN_MS);
    return () => {
      clearTimeout(again);
      over.abort();
    };
  }, [api, isWanted, passkeys, times]);
}

/** A passkey, offered by the browser or asked for with the button. */
export function PasskeyWay({ onIn }: { onIn: (done: Schemas['SignedIn']) => void }) {
  const texts = useMessages().signInPage;
  const { passkeys } = usePlatform();
  const starting = useAct('/api/v1/auth/passkey/start');
  const finishing = useAct('/api/v1/auth/passkey/finish');
  const [wasClosed, setWasClosed] = useState(false);
  const [isAsking, setIsAsking] = useState(false);
  const finish = async ({ challenge_id }: Started, passkey: Schemas['PasskeyProof']) => {
    const outcome = await finishing.act({ challenge_id, passkey, client: 'web' });
    if (outcome.type === 'ok') {
      onIn(outcome.value);
    }
  };
  /** The offer stands still until the question is over. */
  const during = async (ask: () => Promise<void>) => {
    setWasClosed(false);
    setIsAsking(true);
    await ask();
    setIsAsking(false);
  };
  useOffer(!isAsking, (started, proof) => {
    void during(() => finish(started, proof));
  });
  if (!passkeys.works) {
    return null;
  }
  const use = async () => {
    const started = await starting.act({});
    if (started.type !== 'ok') {
      return;
    }
    const passkey = await passkeys.use(started.value.passkey);
    if (passkey === null) {
      setWasClosed(true);
      return;
    }
    await finish(started.value, passkey);
  };
  return (
    <>
      <Button quiet busy={starting.busy || finishing.busy} onPress={() => void during(use)}>
        {texts.withPasskey}
      </Button>
      {wasClosed && <Alert>{texts.noPasskey}</Alert>}
      <Failed failure={starting.failure ?? finishing.failure} />
    </>
  );
}
