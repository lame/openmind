import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { momentText } from '../../domain/days.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, LongTextField, TextField } from '../../parts/form.tsx';
import { OpenFilled } from '../../parts/filled-form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Prose, Section } from '../../ui/page.tsx';

type ToSign = Schemas['FormToSign'];
type Question = Schemas['Question'];
type Answer = Schemas['Answer'];

/** Waivers and questions before a visit. Not shown to those who are asked nothing. */
export function FormsOf({ person }: { person: string }) {
  const texts = useMessages().bookingPage;
  return (
    <Shown isQuiet reading={useRead('/api/v1/me/forms', { person_id: person })}>
      {(forms) =>
        forms.to_sign.length + forms.signed.length > 0 && (
          <Section title={texts.forms}>
            <List>
              {forms.to_sign.map((form) => (
                <Missing key={`${form.form_id} ${form.edition}`} form={form} person={person} />
              ))}
              {forms.signed.map((form) => (
                <Signed key={form.form_answer_id} form={form} />
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}

function Signed({ form }: { form: Schemas['SignedForm'] }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const title = inLanguage(form.title, language, own) ?? '';
  return (
    <Item actions={<OpenFilled title={title} answer={form.form_answer_id} />}>
      {title}
      <Note>
        {texts.signedOn(momentText(form.signed_at, language))} {!form.counts && texts.signAgain}
      </Note>
    </Item>
  );
}

function Missing({ form, person }: { form: ToSign; person: string }) {
  const messages = useMessages();
  const texts = messages.bookingPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const copy = inLanguage(form.content.copy, language, own);
  const questions = form.content.questions;
  const isWaiver = form.kind === 'waiver';
  return (
    <Item
      actions={
        <OpenForm label={texts.fillIn} title={copy?.title ?? ''}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/me/forms/sign"
              submit={isWaiver ? texts.signIt : texts.sendForm}
              read={(typed) => ({
                person_id: person,
                form_id: form.form_id,
                edition: form.edition,
                answers: readAnswers(questions, typed),
                signed_name: typed.text('signed_name'),
              })}
              onDone={close}
              more={cancel}
            >
              <Prose>{copy?.text ?? ''}</Prose>
              {questions.map((question) => (
                <Ask key={question.key} question={question} />
              ))}
              {isWaiver && (
                <TextField
                  name="signed_name"
                  required
                  label={texts.signedName}
                  autoComplete="name"
                />
              )}
            </ActForm>
          )}
        </OpenForm>
      }
    >
      <strong>{copy?.title}</strong>
      <Note>{texts.toSign}</Note>
    </Item>
  );
}

const nameOf = ({ key }: Question): string => `answers.${key}`;

function Ask({ question }: { question: Question }) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const asked = inLanguage(question.ask, language, own) ?? '';
  const label = question.required ? asked : texts.optional(asked);
  const name = nameOf(question);
  const { kind } = question;
  if (kind.type === 'text') {
    return <LongTextField name={name} label={label} required={question.required} />;
  }
  const choices =
    kind.type === 'yes_no'
      ? [['yes', texts.yes] as const, ['no', texts.no] as const]
      : kind.options.map((one, at) => [String(at), inLanguage(one, language, own) ?? ''] as const);
  return (
    <ChoicesField
      kind="one"
      name={name}
      required={question.required}
      label={label}
      chosen={[]}
      choices={
        // A dot that was picked cannot be taken back otherwise.
        question.required ? choices : [...choices, ['', texts.noAnswer]]
      }
    />
  );
}

function readAnswers(questions: readonly Question[], typed: Typed): Record<string, Answer> {
  const answers = questions.map((question): [string, Answer] | undefined => {
    const said = typed.text(nameOf(question));
    if (said === '') {
      return undefined;
    }
    switch (question.kind.type) {
      case 'text':
        return [question.key, { type: 'text', text: said }];
      case 'yes_no':
        return [question.key, { type: 'yes_no', yes: said === 'yes' }];
      case 'one_of':
        return [question.key, { type: 'one_of', option: Number(said) }];
    }
  });
  return Object.fromEntries(answers.filter((one) => one !== undefined));
}
