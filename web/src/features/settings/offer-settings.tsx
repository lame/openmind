import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer, useOwnLanguage } from '../../parts/company.ts';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

const KINDS = ['class', 'course', 'workshop', 'appointment', 'rental'] as const;
const DELIVERIES = ['in_person', 'hybrid', 'online_group', 'online_one_to_one'] as const;

type Copies = Service['copy'];

/** The languages a text is asked for in: the company's own, then the reader's, then those it has. */
function useCopyLanguages(now: Copies): string[] {
  const own = useOwnLanguage();
  const language = useLanguage();
  const others = own.startsWith(language) ? [] : [language];
  return [...new Set([own, ...others, ...Object.keys(now)])];
}

/** The first language has the names that the server uses, so its mistakes are shown there. */
const fieldsOf = (tag: string, at: number): string => (at === 0 ? 'copy' : tag);

function readCopy(typed: Typed, languages: readonly string[]): Copies {
  const said = languages.map((tag, at) => {
    const fields = fieldsOf(tag, at);
    const copy = {
      name: typed.text(`${fields}.name`),
      summary: typed.text(`${fields}.summary`),
      description: typed.text(`${fields}.description`),
    };
    return [tag, copy] as const;
  });
  // Another language may stay empty. The first one is needed.
  return Object.fromEntries(said.filter(([, { name }], at) => at === 0 || name !== ''));
}

const readFacts = (typed: Typed) => ({
  minutes: typed.number('minutes'),
  default_capacity: typed.number('default_capacity'),
  delivery: DELIVERIES.find((one) => one === typed.text('delivery')) ?? 'in_person',
});

function ServiceFields({
  languages,
  now,
}: {
  languages: readonly string[];
  now: Pick<Service, 'copy' | 'minutes' | 'default_capacity' | 'delivery'>;
}) {
  const texts = useMessages().settingsPage;
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  const labelled = (label: string, tag: string) =>
    languages.length > 1 ? `${label} · ${names.of(tag) ?? tag}` : label;
  return (
    <>
      {languages.map((tag, at) => (
        <CopyFields
          key={tag}
          fields={fieldsOf(tag, at)}
          now={now.copy[tag]}
          label={(label) => labelled(label, tag)}
        />
      ))}
      <SelectField
        name="delivery"
        label={texts.delivery}
        value={now.delivery}
        choices={DELIVERIES.map((one) => [one, texts.deliveries[one]])}
      />
      <TextField name="minutes" type="number" label={texts.minutes} value={now.minutes} />
      <TextField
        name="default_capacity"
        type="number"
        label={texts.places}
        value={now.default_capacity}
      />
    </>
  );
}

function CopyFields({
  fields,
  now,
  label,
}: {
  fields: string;
  now: Schemas['ServiceCopy'] | undefined;
  label: (label: string) => string;
}) {
  const texts = useMessages().settingsPage;
  return (
    <>
      <TextField name={`${fields}.name`} label={label(texts.name)} value={now?.name} />
      <TextField name={`${fields}.summary`} label={label(texts.summary)} value={now?.summary} />
      <LongTextField
        name={`${fields}.description`}
        label={label(texts.description)}
        value={now?.description ?? ''}
      />
    </>
  );
}

export function OfferSettings() {
  const texts = useMessages().settingsPage;
  const me = useMe();
  // What is offered belongs to the whole company, so a manager of one studio only reads it.
  const canEdit = me?.permissions.some(
    ({ permission, studio_id }) => permission === 'offer.edit' && studio_id == null,
  );
  return (
    <Section title={texts.offer}>
      <Shown reading={useRead('/api/v1/services')}>
        {({ items }) => (
          <>
            {items.length === 0 && <Note>{texts.nothing}</Note>}
            <List>
              {items.map((service) => (
                <OneService key={service.service_id} service={service} canEdit={canEdit === true} />
              ))}
            </List>
          </>
        )}
      </Shown>
      {canEdit === true && <NewService />}
    </Section>
  );
}

function OneService({ service, canEdit }: { service: Service; canEdit: boolean }) {
  const messages = useMessages();
  const texts = messages.settingsPage;
  const { nameOf } = useOffer();
  const { service_id, version } = service;
  const languages = useCopyLanguages(service.copy);
  const name = nameOf(service_id);
  const actions = canEdit && (
    <>
      <OpenForm label={texts.change} title={name}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/services/change"
            version={version}
            read={(typed, opened) => ({
              service_id,
              version: opened,
              copy: readCopy(typed, languages),
              ...readFacts(typed),
            })}
            onDone={close}
            more={cancel}
          >
            <ServiceFields languages={languages} now={service} />
          </ActForm>
        )}
      </OpenForm>
      <ActButton path="/api/v1/services/archive" input={{ service_id }}>
        {messages.remove}
      </ActButton>
    </>
  );
  return (
    <Item actions={actions}>
      {name}
      <Note>
        {texts.kinds[service.kind]} · {messages.schedulePage.minutes(service.minutes)}
      </Note>
    </Item>
  );
}

const NEW = {
  copy: {},
  minutes: 60,
  default_capacity: 10,
  delivery: 'in_person',
} as const;

function NewService() {
  const texts = useMessages().settingsPage;
  const languages = useCopyLanguages(NEW.copy);
  return (
    <OpenForm label={texts.addService}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/services/create"
          read={(typed) => ({
            kind: KINDS.find((kind) => kind === typed.text('kind')) ?? 'class',
            copy: readCopy(typed, languages),
            ...readFacts(typed),
          })}
          onDone={close}
          more={cancel}
        >
          <SelectField
            name="kind"
            label={texts.kind}
            value="class"
            choices={KINDS.map((kind) => [kind, texts.kinds[kind]])}
          />
          <ServiceFields languages={languages} now={NEW} />
        </ActForm>
      )}
    </OpenForm>
  );
}
