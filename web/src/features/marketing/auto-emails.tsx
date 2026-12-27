import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useCompanyLanguages } from '../../parts/company.ts';
import { InLanguages, readCopies } from '../../parts/copy-fields.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { canFor, type Me, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Words } from '../../ui/media.tsx';
import { Alert, Button, Note, Row, Section } from '../../ui/page.tsx';
import { type RowForm, Rows } from './rows.tsx';

type Auto = Schemas['AutoEmailInfo'];

/** What goes to one client by itself, and whether it does. */
export function AutoEmails() {
  const texts = useMessages().autoEmailsPage;
  const [chosen, setChosen] = useState<string>();
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <OpenStudio chosen={chosen} may={['marketing.edit']} onPick={setChosen}>
        {({ studio_id }) => <OfStudio studio={studio_id} />}
      </OpenStudio>
    </Section>
  );
}

function OfStudio({ studio }: { studio: string }) {
  const texts = useMessages().autoEmailsPage;
  const formsOf = useForms();
  return (
    <Shown reading={useRead('/api/v1/marketing/auto-emails')}>
      {({ items, can_send }) => (
        <Rows
          rows={items.filter(({ studio_id }) => studio_id === studio)}
          idOf={({ occasion }) => occasion}
          nameOf={({ occasion }) => texts.names[occasion]}
          empty=""
          forms={(email) => formsOf(email, can_send)}
        >
          {(email) => <Facts email={email} />}
        </Rows>
      )}
    </Shown>
  );
}

function Facts({ email: { occasion, is_on, number, sent } }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  const facts = [
    is_on ? texts.isOn : texts.isOff,
    texts.when[occasion](number),
    sent > 0 && texts.sent(sent),
  ];
  return (
    <>
      {texts.names[occasion]}
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </>
  );
}

type Step = 'look' | 'turnOn' | 'turnOff' | 'change';

function stepsOf(
  me: Me | null | undefined,
  { studio_id, is_on }: Auto,
  canSend: boolean,
): readonly Step[] {
  const mayTurnOn = canSend && canFor(me, 'marketing.approve', studio_id);
  if (is_on) {
    return ['look', 'turnOff', 'change'];
  }
  return mayTurnOn ? ['look', 'turnOn', 'change'] : ['look', 'change'];
}

function useForms(): (email: Auto, canSend: boolean) => readonly RowForm<Auto>[] {
  const messages = useMessages();
  const me = useMe();
  const labels = { ...messages.autoEmailsPage, change: messages.marketingPage.change };
  return (email, canSend) =>
    stepsOf(me, email, canSend).map((step) => {
      const Form = FORMS[step];
      return {
        label: labels[step],
        show: (row, close, cancel) => <Form email={row} close={close} cancel={cancel} />,
      };
    });
}

interface Doing {
  readonly email: Auto;
  readonly close: () => void;
  readonly cancel: ReactNode;
}

const FORMS: Readonly<Record<Step, (doing: Doing) => ReactNode>> = {
  look: LookAtIt,
  turnOn: TurnOn,
  turnOff: TurnOff,
  change: ChangeIt,
};

function LookAtIt({ email, close }: Doing) {
  const messages = useMessages();
  return (
    <>
      <AsItIs email={email} />
      <Row>
        <Button quiet onPress={close}>
          {messages.close}
        </Button>
      </Row>
    </>
  );
}

/** Its words, whom it is for, and how many that would have been. */
function AsItIs({ email }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  const { occasion, letters, link, needs_a_yes } = email;
  return (
    <>
      {Object.entries(letters).map(([language, { subject, text, button }]) => (
        <div key={language} lang={language}>
          <p>
            <strong>{subject}</strong>
          </p>
          <Words>{text}</Words>
          <Words>{link == null ? button : `${button}: ${link}`}</Words>
        </div>
      ))}
      <Note>{texts.ends}</Note>
      <p>{texts.when[occasion](email.number)}</p>
      <Note>{needs_a_yes ? texts.needsYes : texts.needsNoNo}</Note>
      <Reach email={email} />
    </>
  );
}

function Reach({ email: { studio_id, occasion } }: { email: Auto }) {
  const texts = useMessages().autoEmailsPage;
  const reading = useRead('/api/v1/marketing/auto-emails/reach', { studio_id, occasion });
  return (
    <Shown reading={reading}>{({ people, emails }) => <p>{texts.reach(people, emails)}</p>}</Shown>
  );
}

function TurnOn({ email, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  if (email.occasion === 'review' && email.link == null) {
    return (
      <>
        <Alert>{texts.needsLink}</Alert>
        <Row>{cancel}</Row>
      </>
    );
  }
  return (
    <Turn email={email} isOn close={close} cancel={cancel}>
      <AsItIs email={email} />
      <Note>{texts.onNow}</Note>
    </Turn>
  );
}

function TurnOff({ email, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  return (
    <Turn email={email} isOn={false} close={close} cancel={cancel}>
      <p>{texts.offNow}</p>
    </Turn>
  );
}

function Turn({
  email: { studio_id, occasion, version },
  isOn,
  close,
  cancel,
  children,
}: Doing & { isOn: boolean; children: ReactNode }) {
  const texts = useMessages().autoEmailsPage;
  return (
    <ActForm
      path="/api/v1/marketing/auto-emails/turn"
      submit={isOn ? texts.turnOn : texts.turnOff}
      read={() => ({ studio_id, occasion, is_on: isOn, version })}
      onDone={close}
      more={cancel}
    >
      {children}
    </ActForm>
  );
}

const PATH = 'letters';
const PARTS = ['subject', 'text', 'button'];
/** The same as in the form for a group. The server has the last word on both. */
const LARGEST = 65_535;

const base = (language: string) => language.split('-')[0];

/** The company's own first. One that differs only by country needs no words of its own. */
function useLanguages(letters: Auto['letters']): readonly string[] {
  const [own, ...others] = useCompanyLanguages();
  const written = Object.keys(letters);
  const bases = [own, ...written].map(base);
  const more = others.filter((language) => !bases.includes(base(language)));
  return [...new Set([own, ...written, ...more])];
}

/** Of each language, all or nothing. The first is needed. */
function missingIn(typed: Typed, languages: readonly string[]): string[] {
  return languages.flatMap((language, at) => {
    const fields = PARTS.map((part) =>
      at === 0 ? `${PATH}.${part}` : `${PATH}.${language}.${part}`,
    );
    const empty = fields.filter((name) => typed.text(name) === '');
    return at > 0 && empty.length === fields.length ? [] : empty;
  });
}

function ChangeIt({ email, close, cancel }: Doing) {
  const texts = useMessages().autoEmailsPage;
  const { studio_id, occasion, letters, is_on, version } = email;
  const languages = useLanguages(letters);
  const hasLink = occasion === 'review';
  return (
    <ActForm
      path="/api/v1/marketing/auto-emails/change"
      needs={(typed) => ['number', ...(hasLink ? ['link'] : []), ...missingIn(typed, languages)]}
      wholes={['number']}
      misfits={(typed) => (typed.number('number') > LARGEST ? ['number'] : [])}
      read={(typed) => ({
        studio_id,
        occasion,
        version,
        number: typed.number('number'),
        link: hasLink ? typed.text('link') : null,
        letters: readCopies(typed, { path: PATH, languages, title: 'subject' }, (text) => ({
          subject: text('subject'),
          text: text('text'),
          button: text('button'),
        })),
      })}
      onDone={close}
      more={cancel}
    >
      {is_on && <Note>{texts.offAfter}</Note>}
      <Fields email={email} languages={languages} />
    </ActForm>
  );
}

function Fields({
  email: { occasion, number, least, most, link, letters },
  languages,
}: {
  email: Auto;
  languages: readonly string[];
}) {
  const { autoEmailsPage: texts, emailsPage } = useMessages();
  const isOfPass = occasion === 'pass_ends_soon' || occasion === 'pass_ends_last';
  const textHint = isOfPass ? texts.passHint : emailsPage.textHint;
  return (
    <>
      <TextField
        name="number"
        type="number"
        label={texts.numbers[occasion]}
        hint={texts.range(least, most)}
        value={number}
      />
      {occasion === 'review' && (
        <TextField name="link" label={texts.link} hint={texts.linkHint} value={link ?? ''} />
      )}
      <InLanguages path={PATH} languages={languages}>
        {({ tag, fields, label }) => (
          <>
            <TextField
              name={`${fields}.subject`}
              label={label(emailsPage.subject)}
              hint={fields === PATH ? undefined : emailsPage.otherHint}
              value={letters[tag]?.subject}
            />
            <LongTextField
              name={`${fields}.text`}
              label={label(emailsPage.text)}
              hint={fields === PATH ? textHint : undefined}
              value={letters[tag]?.text}
            />
            <TextField
              name={`${fields}.button`}
              label={label(texts.button)}
              value={letters[tag]?.button}
            />
          </>
        )}
      </InLanguages>
      <Note>{texts.ends}</Note>
    </>
  );
}
