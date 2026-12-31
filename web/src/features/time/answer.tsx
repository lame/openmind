import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField } from '../../parts/form.tsx';
import { Row } from '../../ui/page.tsx';
import type { Card } from './place.ts';

/** What a manager says to a week that was sent. */
export function Answer({ studioId, card }: { studioId: string; card: Card }) {
  const texts = useMessages().timePage;
  const { state, version } = card.week;
  const which = {
    studio_id: studioId,
    person_id: card.person_id,
    monday: card.monday,
  };
  return state === 'open' ? null : (
    <Row>
      {state === 'sent' && (
        <ActButton path="/api/v1/time-cards/approve" input={{ ...which, version }}>
          {texts.approve}
        </ActButton>
      )}
      <OpenForm label={texts.giveBack}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/time-cards/give-back"
            version={version}
            submit={texts.giveBack}
            needs={() => ['because']}
            read={(typed, opened) => ({
              ...which,
              because: typed.text('because'),
              version: opened,
            })}
            onDone={close}
            more={cancel}
          >
            <LongTextField name="because" label={texts.whatIsWrong} />
          </ActForm>
        )}
      </OpenForm>
    </Row>
  );
}
