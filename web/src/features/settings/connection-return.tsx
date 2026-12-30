import { useEffect, useRef, useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Page } from '../../ui/page.tsx';
import { type ConnectedFrom, KEPT, KEPT_FROM } from '../../parts/connection.tsx';

type Texts = ReturnType<typeof useMessages>['connectionsPage'];

/** What some refusals mean on this page. The first two are the same to someone who typed no code. */
const meant = (failure: Failure | undefined, { over, other }: Texts): string | undefined => {
  const texts: Partial<Record<Schemas['ProblemCode'], string>> = {
    code_over: over,
    wrong_code: over,
    already_there: other,
  };
  return failure?.type === 'problem' ? texts[failure.problem.code] : undefined;
};

/** Where every provider sends people back to. */
export function ConnectionReturn({
  state,
  code,
  onRead,
  onDone,
}: {
  state: string;
  code: string;
  /** Takes them out of the address. */
  onRead: () => void;
  /** Goes back to the page where it began. */
  onDone: (from: ConnectedFrom) => void;
}) {
  const texts = useMessages().connectionsPage;
  const { kept } = usePlatform();
  const finishing = useAct('/api/v1/connections/finish');
  const [lost, setLost] = useState<string>();
  const isStarted = useRef(false);
  const [from, setFrom] = useState<ConnectedFrom>('apps');

  const finish = async () => {
    const browser_secret = kept.take(KEPT);
    const began = kept.take(KEPT_FROM) === 'week' ? 'week' : 'apps';
    setFrom(began);
    if (browser_secret === null || code === '') {
      setLost(browser_secret === null ? texts.over : texts.saidNo);
      return;
    }
    const outcome = await finishing.act({ challenge_id: state, browser_secret, code });
    if (outcome.type === 'ok') {
      onDone(began);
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

  const { failure } = finishing;
  const said = meant(failure, texts) ?? lost;
  const isStopped = said !== undefined || failure !== undefined;
  return (
    <Page title={texts.title}>
      {said !== undefined && <Alert>{said}</Alert>}
      {said === undefined && <Failed failure={failure} />}
      {isStopped ? (
        <Button
          onPress={() => {
            onDone(from);
          }}
        >
          {from === 'week' ? texts.backToWeek : texts.back}
        </Button>
      ) : (
        <p role="status">{texts.returning}</p>
      )}
    </Page>
  );
}
