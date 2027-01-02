import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { type Service, useOffer } from '../../parts/company.ts';
import { LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { WhoCanGive } from './substitute-rules.tsx';
import { InLanguages, readCopies, untitled, useCopyLanguages } from '../../parts/copy-fields.tsx';

const KINDS = ['class', 'course', 'workshop', 'appointment', 'rental'] as const;
/** Someone else can take these over. A private session is with the person who was chosen. */
const GIVEN_TO_MANY = ['class', 'course', 'workshop'];
const DELIVERIES = ['in_person', 'hybrid', 'online_group', 'online_one_to_one'] as const;

const COPY = 'copy';
const readCopy = (typed: Typed, languages: readonly string[]) =>
  readCopies(typed, { path: COPY, languages, title: 'name' }, (text) => ({
    name: text('name'),
    summary: text('summary'),
    description: text('description'),
  }));

const unnamed = (typed: Typed, languages: readonly string[]): string[] =>
  untitled(typed, { path: COPY, languages, title: 'name' }, (fields) => [
    `${fields}.summary`,
    `${fields}.description`,
  ]);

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
  return (
    <>
      <InLanguages path={COPY} languages={languages}>
        {({ tag, fields, label }) => (
          <CopyFields fields={fields} now={now.copy[tag]} label={label} />
        )}
      </InLanguages>
      <SelectField
        name="delivery"
        label={texts.delivery}
        value={now.delivery}
        choices={DELIVERIES.map((one) => [one, texts.deliveries[one]])}
      />
      <TextField name="minutes" type="number" label={texts.minutes} value={now.minutes} />
      <TextField
        key={now.default_capacity}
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
      <TextField
        name={`${fields}.name`}
        required={fields === COPY}
        label={label(texts.name)}
        value={now?.name}
      />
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
  return (
    <Section title={texts.offer}>
      <Services />
    </Section>
  );
}

/** The kinds of sessions, and a button for one more. */
export function Services() {
  const texts = useMessages().settingsPage;
  const canEdit = canFor(useMe(), 'offer.edit', null);
  return (
    <>
      <Shown reading={useRead('/api/v1/services')}>
        {({ items }) => (
          <>
            {items.length === 0 && <Note>{texts.nothing}</Note>}
            <List>
              {items.map((service) => (
                <OneService key={service.service_id} service={service} canEdit={canEdit} />
              ))}
            </List>
          </>
        )}
      </Shown>
      {canEdit && <NewService />}
    </>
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
            needs={(typed) => unnamed(typed, languages)}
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
      {GIVEN_TO_MANY.some((kind) => kind === service.kind) && (
        <WhoCanGive serviceId={service_id} name={name} />
      )}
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

/** A private session is for one person, as a rule. */
const usualPlaces = (kind: string): number => (kind === 'appointment' ? 1 : NEW.default_capacity);

function NewService() {
  const texts = useMessages().settingsPage;
  const [kind, setKind] = useState('class');
  const languages = useCopyLanguages(NEW.copy);
  return (
    <OpenForm label={texts.addService}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/services/create"
          needs={(typed) => unnamed(typed, languages)}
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
            value={kind}
            choices={KINDS.map((one) => [one, texts.kinds[one]])}
            onPick={setKind}
          />
          <ServiceFields
            languages={languages}
            now={{ ...NEW, default_capacity: usualPlaces(kind) }}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
