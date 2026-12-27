import { useState } from 'react';
import type { ActPath } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Button, Note, Page } from '../../ui/page.tsx';

interface Ending {
  readonly title: string;
  readonly mean: string;
  readonly press: string;
  readonly done: string;
}

/** Where the link at the end of an email with news leads. */
export function StopPage({ token }: { token: string }) {
  const texts = useMessages().emailsPage;
  const says = {
    title: texts.stopTitle,
    mean: texts.stopMean,
    press: texts.stopIt,
    done: texts.stopped,
  };
  return <EndPage path="/api/v1/marketing-emails/stop" token={token} says={says} />;
}

/** The same for someone who only does not want to be asked back. */
export function PausePage({ token }: { token: string }) {
  const texts = useMessages().autoEmailsPage;
  const says = {
    title: texts.pauseTitle,
    mean: texts.pauseMean,
    press: texts.pauseIt,
    done: texts.paused,
  };
  return <EndPage path="/api/v1/marketing-emails/pause" token={token} says={says} />;
}

/** It asks once more, because programs that check emails open every link in them. */
function EndPage({
  path,
  token,
  says,
}: {
  path: Extract<ActPath, `/api/v1/marketing-emails/${string}`>;
  token: string;
  says: Ending;
}) {
  const texts = useMessages().emailsPage;
  const ending = useAct(path);
  const [isDone, setIsDone] = useState(false);
  const { failure } = ending;
  const isWrong = failure?.type === 'problem' && failure.problem.code === 'not_found';
  const end = async () => {
    const outcome = await ending.act({ token });
    setIsDone(outcome.type === 'ok');
  };
  return (
    <Page title={says.title}>
      <div role="status">
        {isDone && (
          <>
            <p>{says.done}</p>
            <Note>{texts.again}</Note>
          </>
        )}
      </div>
      {!isDone && (
        <>
          <p>{says.mean}</p>
          <Button busy={ending.busy} onPress={() => void end()}>
            {says.press}
          </Button>
        </>
      )}
      <Failed failure={failure} />
      {isWrong && <Note>{texts.orAccount}</Note>}
    </Page>
  );
}
