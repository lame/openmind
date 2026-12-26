import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { Form, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button } from '../../ui/page.tsx';

type Outlook = Schemas['ExperimentOutlook'];
/** What someone knows better than an earlier test. */
interface Said {
  readonly visitors_a_week?: number;
  readonly rate_bps?: number;
}

const PATH = '/api/v1/marketing/experiments/foresee';
/** More than any studio has, and still a number that the server can read. */
const MOST = 1_000_000;

const readSaid = (typed: Typed): Said => ({
  ...(typed.text('visitors_a_week') !== '' && {
    visitors_a_week: Math.min(Math.max(typed.number('visitors_a_week'), 0), MOST),
  }),
  ...(typed.text('rate') !== '' && { rate_bps: toBps(typed.text('rate')) }),
});

function useAsked({ slot, goal, versions }: Schemas['ExperimentInfo'], said: Said) {
  const least_share_bps = Math.min(...versions.map(({ share_bps }) => share_bps));
  return useRead(PATH, { slot, goal, least_share_bps, ...said });
}

/** How long a test will take. The fields begin with what an earlier test in the same part knows. */
export function HowLong({ test, close }: { test: Schemas['ExperimentInfo']; close: () => void }) {
  const messages = useMessages();
  const texts = messages.testsPage;
  const [said, setSaid] = useState<Said>({});
  const answer = useAsked(test, said);
  return (
    <Shown reading={useAsked(test, {})}>
      {({ visitors_a_week, rate_bps }) => (
        <>
          <Form
            acting={{ busy: false, failure: undefined }}
            submit={texts.reckon}
            onSend={(typed) => {
              setSaid(readSaid(typed));
            }}
            more={
              <Button quiet onPress={close}>
                {messages.marketingPage.goBack}
              </Button>
            }
          >
            <TextField
              name="visitors_a_week"
              type="number"
              label={texts.visitorsAWeek}
              hint={texts.visitorsAWeekHint}
              value={visitors_a_week ?? undefined}
            />
            <TextField
              name="rate"
              type="number"
              label={texts.rateNow}
              hint={texts.goals[test.goal]}
              value={typeof rate_bps === 'number' ? rate_bps / 100 : undefined}
            />
          </Form>
          <Shown reading={answer}>{(outlook) => <Answer outlook={outlook} />}</Shown>
        </>
      )}
    </Shown>
  );
}

function Answer({ outlook: { days, is_worth_it } }: { outlook: Outlook }) {
  const texts = useMessages().testsPage;
  const weeks = Math.ceil((days ?? 0) / 7);
  const says = is_worth_it ? texts.takes(weeks) : texts.takesTooLong(weeks);
  return <p role="status">{typeof days === 'number' ? says : texts.cannotTell}</p>;
}
