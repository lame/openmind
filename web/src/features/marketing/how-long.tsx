import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { toBps } from '../../domain/percent.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { wrongIn } from '../../parts/act.tsx';
import { Failed, Form, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note } from '../../ui/page.tsx';

type Outlook = Schemas['ExperimentOutlook'];
/** What someone knows better than an earlier test. */
interface Said {
  readonly visitors_a_week?: number;
  readonly rate_bps?: number;
}

const PATH = '/api/v1/marketing/experiments/foresee';
/** After that the number of weeks says nothing any more. */
const TWO_YEARS = 104;

/** The names of the fields that hold what can't be. An empty one is no fault. */
function misfits(typed: Typed): readonly string[] {
  const visitors = typed.text('visitors_a_week');
  const rate = Number(typed.text('rate'));
  return [
    ...(/^\d{0,7}$/.test(visitors) ? [] : ['visitors_a_week']),
    ...(rate >= 0 && rate <= 100 ? [] : ['rate']),
  ];
}

const readSaid = (typed: Typed): Said => ({
  ...(typed.text('visitors_a_week') !== '' && {
    visitors_a_week: typed.number('visitors_a_week'),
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
  const [wrong, setWrong] = useState<readonly string[]>([]);
  const { outcome } = useAsked(test, said);
  const answer = outcome?.type === 'ok' ? outcome.value : undefined;
  return (
    <Shown reading={useAsked(test, {})}>
      {({ visitors_a_week, rate_bps, is_from_earlier }) => (
        <>
          <Form
            acting={{
              busy: false,
              failure:
                wrong.length === 0
                  ? undefined
                  : wrongIn(wrong.map((field) => ({ field, code: 'wrong_form' }))),
            }}
            submit={texts.reckon}
            onSend={(typed) => {
              const found = misfits(typed);
              setWrong(found);
              if (found.length === 0) {
                setSaid(readSaid(typed));
              }
            }}
            more={
              <Button quiet onPress={close}>
                {messages.marketingPage.goBack}
              </Button>
            }
          >
            {is_from_earlier && <Note>{texts.fromEarlier}</Note>}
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
          <Answer outlook={wrong.length === 0 ? answer : undefined} moves={test.moves} />
          <Failed failure={outcome?.type === 'ok' ? undefined : outcome} />
        </>
      )}
    </Shown>
  );
}

/** It stays while its words change, so a screen reader says the new ones. */
function Answer({ outlook, moves }: { outlook: Outlook | undefined; moves: boolean }) {
  const texts = useMessages().testsPage;
  const says = useAnswer(outlook);
  const isTime = typeof outlook?.days === 'number';
  return (
    <p role="status">{[says, isTime && moves && texts.movesTake].filter(Boolean).join(' ')}</p>
  );
}

function useAnswer(outlook: Outlook | undefined): string | undefined {
  const texts = useMessages().testsPage;
  if (outlook === undefined) {
    return undefined;
  }
  const { days, visitors_a_week, rate_bps, is_worth_it } = outlook;
  if (typeof days !== 'number') {
    return visitors_a_week === 0 || rate_bps === 0 ? texts.neverShows : texts.cannotTell;
  }
  const weeks = Math.ceil(days / 7);
  if (is_worth_it) {
    return texts.takes(weeks);
  }
  return texts.takesTooLong(weeks > TWO_YEARS ? texts.overTwoYears : texts.aboutWeeks(weeks));
}
