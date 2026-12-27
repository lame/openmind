import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, later } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useTermsText } from './facts.ts';
import type { Around } from './place.ts';
import { isForTeaching } from './read-terms.ts';
import { TermsForm } from './terms-form.tsx';

type OfStudio = Schemas['StudioPayTerms'];
type OfPerson = Schemas['PersonPayTerms'];
type Agreed = Schemas['AgreedPay'];

/** What terms are for. Those that begin later for the same take their place. */
const partOf = ({ terms: { type }, service_id }: Agreed): string => {
  if (isForTeaching(type)) {
    return service_id ?? 'teaching';
  }
  return type === 'hourly' ? 'hours' : 'rest';
};

/** Whether they do not count any more: they ended, or others took their place. */
const isOver = (one: Agreed, all: readonly Agreed[], today: string): boolean =>
  (one.until != null && one.until < today) ||
  all.some(
    (other) => partOf(other) === partOf(one) && other.from > one.from && other.from <= today,
  );

/** What was agreed with everyone who works in a studio. */
export function TermsOfAll({ studioId, edits }: Around) {
  const texts = useMessages().staffPayPage;
  return (
    <Shown reading={useRead('/api/v1/pay/terms', { studio_id: studioId })}>
      {(all) => (
        <>
          <Note>{texts.termsWhy}</Note>
          {all.items.map((one) => (
            <TermsOfOne key={one.person_id} studioId={studioId} all={all} one={one} edits={edits} />
          ))}
        </>
      )}
    </Shown>
  );
}

function TermsOfOne({
  studioId,
  all: { currency, today },
  one: { person_id, person, agreed, may_change },
  edits,
}: {
  studioId: string;
  all: OfStudio;
  one: OfPerson;
  edits: boolean;
}) {
  const texts = useMessages().staffPayPage;
  const mayChange = edits && may_change;
  return (
    <Section title={person}>
      {agreed.length === 0 && <Note>{texts.noTerms}</Note>}
      <List>
        {agreed.map((one) => (
          <OneAgreed
            key={one.agreement_id}
            studioId={studioId}
            currency={currency}
            today={today}
            agreed={one}
            isPast={isOver(one, agreed, today)}
            mayChange={mayChange}
          />
        ))}
      </List>
      {mayChange && (
        <OpenForm label={texts.agree} said={texts.agreeFor(person)} title={texts.agreeFor(person)}>
          {(close, cancel) => (
            <TermsForm
              studioId={studioId}
              personId={person_id}
              currency={currency}
              today={today}
              onDone={close}
              cancel={cancel}
            />
          )}
        </OpenForm>
      )}
      {edits && !may_change && <Note>{texts.ownPay}</Note>}
    </Section>
  );
}

function OneAgreed({
  studioId,
  currency,
  today,
  agreed: { agreement_id, service, terms, from, until },
  isPast,
  mayChange,
}: {
  studioId: string;
  currency: string;
  today: string;
  agreed: Agreed;
  isPast: boolean;
  mayChange: boolean;
}) {
  const texts = useMessages().staffPayPage;
  const language = useLanguage();
  const say = useTermsText(currency);
  const what = [service ?? '', say(terms)].filter((part) => part !== '').join(': ');
  const ending = { studio_id: studioId, agreement_id };
  return (
    <Item
      actions={
        mayChange &&
        !isPast &&
        (from > today ? (
          <ActButton
            path="/api/v1/pay/terms/end"
            input={{ ...ending, until: later(from, -1) }}
            said={texts.takeBackOne(what)}
          >
            {texts.takeBack}
          </ActButton>
        ) : (
          <OpenForm label={texts.end} said={texts.endOne(what)}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/pay/terms/end"
                submit={texts.end}
                needs={() => ['until']}
                read={(typed) => ({ ...ending, until: typed.text('until') })}
                onDone={close}
                more={cancel}
              >
                <TextField
                  name="until"
                  type="date"
                  label={texts.lastDay}
                  hint={texts.lastDayHint}
                  value={today}
                />
              </ActForm>
            )}
          </OpenForm>
        ))
      }
    >
      {what}
      <Note>
        {[
          isPast ? texts.before : '',
          texts.fromDay(dateText(from, language)),
          until == null ? '' : texts.untilDay(dateText(until, language)),
        ]
          .filter((part) => part !== '')
          .join(' · ')}
      </Note>
    </Item>
  );
}
