import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Prose, Row, Section } from '../../ui/page.tsx';
import { useCopyLanguages } from '../../parts/copy-fields.tsx';
import { BodyFields, missingTexts, readBody } from './form-fields.tsx';

type Info = Schemas['FormInfo'];
type Edition = Schemas['FormEdition'];
type Question = Schemas['Question'];

/** Waivers and questions that clients answer before a visit. */
export function FormsSettings() {
  const texts = useMessages().formsPage;
  return (
    <Section title={texts.title}>
      {canFor(useMe(), 'offer.edit', null) ? <Forms /> : <Note>{texts.companyOnly}</Note>}
    </Section>
  );
}

function Forms() {
  const texts = useMessages().formsPage;
  return (
    <>
      <Shown reading={useRead('/api/v1/forms/office')}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.none}</p>
          ) : (
            <List>
              {items.map((form) => (
                <OneForm key={form.form_id} form={form} />
              ))}
            </List>
          )
        }
      </Shown>
      <Row>
        <NewForm />
      </Row>
    </>
  );
}

function OneForm({ form }: { form: Info }) {
  const texts = useMessages().formsPage;
  const { nameOf } = useOffer();
  const { asked_for, published, draft } = form;
  const services = asked_for.type === 'services' ? asked_for.service_ids : [];
  const asked =
    asked_for.type === 'everything'
      ? texts.asked.everything
      : services.length === 0
        ? texts.asked.none
        : services.map(nameOf).join(', ');
  const state =
    published == null ? texts.notPublished : draft == null ? texts.published : texts.draft;
  return (
    <Item
      actions={
        <>
          <Change form={form} />
          {draft != null && <Publish form={form} draft={draft} />}
          <AskFor form={form} />
          <Archive form={form} />
        </>
      }
    >
      <strong>{form.name}</strong>
      <Note>
        {texts.kinds[form.kind]} · {state}
      </Note>
      <Note>
        {texts.askedFor}: {asked}
      </Note>
    </Item>
  );
}

const readFacts = (typed: Typed, languages: readonly string[]) => ({
  name: typed.text('name'),
  content: readBody(typed, languages),
  valid_days: typed.maybe('valid_days') === null ? null : typed.number('valid_days'),
});
const MARKS = { 'content.copy': ['content.copy.title'] };

function FactFields({
  name,
  now,
  languages,
}: {
  name: string;
  now: Pick<Edition, 'content' | 'valid_days'>;
  languages: readonly string[];
}) {
  const texts = useMessages().formsPage;
  return (
    <>
      <TextField name="name" required label={texts.name} hint={texts.nameHint} value={name} />
      <BodyFields now={now.content} languages={languages} />
      <TextField
        name="valid_days"
        type="number"
        label={texts.validDays}
        hint={texts.validHint}
        value={now.valid_days ?? ''}
      />
    </>
  );
}

const EMPTY = { content: { copy: {}, questions: [] }, valid_days: null };

function NewForm() {
  const texts = useMessages().formsPage;
  const languages = useCopyLanguages({});
  return (
    <OpenForm label={texts.add}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/forms/create"
          marks={MARKS}
          needs={(typed) => missingTexts(typed, languages)}
          read={(typed) => ({
            kind: typed.text('kind') === 'intake' ? 'intake' : 'waiver',
            ...readFacts(typed, languages),
          })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="kind"
            label={texts.kind}
            value="waiver"
            choices={[
              ['waiver', texts.kinds.waiver],
              ['intake', texts.kinds.intake],
            ]}
          />
          <FactFields name="" now={EMPTY} languages={languages} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Change({ form }: { form: Info }) {
  const messages = useMessages();
  const now = form.draft ?? form.published ?? EMPTY;
  const languages = useCopyLanguages(now.content.copy);
  const label = messages.settingsPage.change;
  return (
    <OpenForm label={label} said={`${label}: ${form.name}`} title={form.name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/forms/change"
          version={form.version}
          marks={MARKS}
          needs={(typed) => missingTexts(typed, languages)}
          read={(typed, opened) => ({
            form_id: form.form_id,
            version: opened,
            ...readFacts(typed, languages),
          })}
          onDone={close}
          more={cancel}
        >
          <FactFields name={form.name} now={now} languages={languages} />
        </ActForm>
      )}
    </OpenForm>
  );
}

/** Shows once more what clients will read, in the version that is published. */
function Publish({ form, draft }: { form: Info; draft: Edition }) {
  const texts = useMessages().formsPage;
  return (
    <OpenForm label={texts.publish} said={`${texts.publish}: ${form.name}`} title={form.name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/forms/publish"
          submit={texts.publish}
          version={form.version}
          read={(typed, opened) => ({
            form_id: form.form_id,
            content: draft.content,
            valid_days: draft.valid_days ?? null,
            sign_again: typed.text('sign_again') === 'nobody' ? 'nobody' : 'everyone',
            version: opened,
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.publishWhy}</Note>
          <Contents content={draft.content} />
          {form.published != null && (
            <SelectField
              name="sign_again"
              label={texts.signAgain}
              value="everyone"
              choices={[
                ['everyone', texts.signAgainWays.everyone],
                ['nobody', texts.signAgainWays.nobody],
              ]}
            />
          )}
        </ActForm>
      )}
    </OpenForm>
  );
}

/** All that is published, in every language that it has. */
function Contents({ content }: { content: Edition['content'] }) {
  const texts = useMessages().formsPage;
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  const own = useOwnLanguage();
  const tags = Object.keys(content.copy).toSorted(
    (one, other) => Number(other === own) - Number(one === own),
  );
  return tags.map((tag) => (
    <section key={tag} lang={tag}>
      <Note>{names.of(tag) ?? tag}</Note>
      <strong>{content.copy[tag]?.title}</strong>
      <Prose>{content.copy[tag]?.text ?? ''}</Prose>
      <ul>
        {content.questions.map((question) => (
          <li key={question.key}>
            {inLanguage(question.ask, tag, own)}
            <Note>{marksOf(question, tag, own, texts)}</Note>
          </li>
        ))}
      </ul>
    </section>
  ));
}

function marksOf(
  { kind, required, sensitive }: Question,
  tag: string,
  own: string,
  texts: ReturnType<typeof useMessages>['formsPage'],
): string {
  const answers =
    kind.type === 'one_of'
      ? kind.options.map((one) => inLanguage(one, tag, own)).join(' / ')
      : texts.answers[kind.type];
  return [answers, required && texts.required, sensitive && texts.sensitive]
    .filter(Boolean)
    .join(' · ');
}

function AskFor({ form }: { form: Info }) {
  const texts = useMessages().formsPage;
  return (
    <OpenForm label={texts.askFor} said={`${texts.askFor}: ${form.name}`} title={form.name}>
      {(close, cancel) => <AskForm form={form} onDone={close} cancel={cancel} />}
    </OpenForm>
  );
}

function AskForm({
  form: { form_id, version, asked_for },
  onDone,
  cancel,
}: {
  form: Info;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().formsPage;
  const { services, nameOf } = useOffer();
  const [isAll, setIsAll] = useState(asked_for.type === 'everything');
  return (
    <ActForm
      path="/api/v1/forms/services/set"
      version={version}
      read={(typed, opened) => ({
        form_id,
        asked_for: isAll
          ? { type: 'everything' }
          : { type: 'services', service_ids: typed.all('asked_for.service_ids') },
        version: opened,
      })}
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="asked_for"
        label={texts.askedFor}
        value={isAll ? 'everything' : 'services'}
        choices={[
          ['everything', texts.asked.everything],
          ['services', texts.asked.services],
        ]}
        onPick={(picked) => {
          setIsAll(picked === 'everything');
        }}
      />
      {!isAll && (
        <ChoicesField
          name="asked_for.service_ids"
          kind="any"
          label={texts.services}
          chosen={asked_for.type === 'services' ? asked_for.service_ids : []}
          choices={services.map(({ service_id }) => [service_id, nameOf(service_id)])}
        />
      )}
    </ActForm>
  );
}

function Archive({ form }: { form: Info }) {
  const texts = useMessages().formsPage;
  return (
    <OpenForm label={texts.archive} said={`${texts.archive}: ${form.name}`} title={form.name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/forms/archive"
          submit={texts.archive}
          read={() => ({ form_id: form.form_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.archiveWhy}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}
