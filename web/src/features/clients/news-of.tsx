import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Note, Row, Section } from '../../ui/page.tsx';

type Consents = Schemas['Consents'];

/** What staff can't change: the person did it with their own hands. The server has the last word. */
const OWN: readonly Consents['evidence'][] = [
  'sign_up',
  'settings',
  'unsubscribe_link',
  'provider_complaint',
];

/** Whether a client agreed to news and offers by email. */
export function NewsOf({ person, canEdit }: { person: string; canEdit: boolean }) {
  const texts = useMessages().emailsPage;
  return (
    <Section title={texts.mine}>
      <Shown reading={useRead('/api/v1/people/consents', { person_id: person })}>
        {(consents) => (
          <>
            {consents.comes_back_since != null && <Alert>{texts.comesBackOf}</Alert>}
            <Said consents={consents} />
            {canEdit && <Change person={person} consents={consents} />}
          </>
        )}
      </Shown>
    </Section>
  );
}

function Said({ consents: { marketing_email, evidence, at } }: { consents: Consents }) {
  const texts = useMessages().emailsPage;
  const language = useLanguage();
  const facts = [
    evidence != null && texts.knownFrom[evidence],
    at != null && momentText(at, language),
  ].filter(Boolean);
  return (
    <>
      <p>{texts.says[marketing_email]}</p>
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </>
  );
}

function Change({ person, consents }: { person: string; consents: Consents }) {
  const texts = useMessages().emailsPage;
  const { marketing_email, evidence } = consents;
  if (marketing_email === 'refused' && OWN.includes(evidence)) {
    return <Note>{texts.onlyThey}</Note>;
  }
  const input = (yes: boolean) => ({ person_id: person, marketing_email: yes });
  return (
    <Row>
      {marketing_email !== 'granted' && (
        <ActButton path="/api/v1/people/consents/set" input={input(true)}>
          {texts.saidYes}
        </ActButton>
      )}
      {marketing_email !== 'refused' && (
        <ActButton path="/api/v1/people/consents/set" input={input(false)}>
          {texts.saidNo}
        </ActButton>
      )}
    </Row>
  );
}
