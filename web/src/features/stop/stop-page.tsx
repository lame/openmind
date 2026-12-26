import { useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Button, Note, Page } from '../../ui/page.tsx';

/**
 * Where the link at the end of an email with news leads. It asks once more, because programs that
 * check emails open every link in them.
 */
export function StopPage({ token }: { token: string }) {
  const texts = useMessages().emailsPage;
  const stopping = useAct('/api/v1/marketing-emails/stop');
  const [isStopped, setIsStopped] = useState(false);
  const { failure } = stopping;
  const isWrong = failure?.type === 'problem' && failure.problem.code === 'not_found';
  const stop = async () => {
    const outcome = await stopping.act({ token });
    setIsStopped(outcome.type === 'ok');
  };
  return (
    <Page title={texts.stopTitle}>
      <div role="status">
        {isStopped && (
          <>
            <p>{texts.stopped}</p>
            <Note>{texts.again}</Note>
          </>
        )}
      </div>
      {!isStopped && (
        <>
          <p>{texts.stopMean}</p>
          <Button busy={stopping.busy} onPress={() => void stop()}>
            {texts.stopIt}
          </Button>
        </>
      )}
      <Failed failure={failure} />
      {isWrong && <Note>{texts.orAccount}</Note>}
    </Page>
  );
}
