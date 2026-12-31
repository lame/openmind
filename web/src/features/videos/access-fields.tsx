import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { InLanguages, readCopies } from '../../parts/copy-fields.tsx';
import { ChoicesField, LongTextField, TextField } from '../../parts/form.tsx';
import { PersonPicker } from '../../parts/person-picker.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';

type Access = Schemas['VideoAccess'];
type Named = Schemas['NamedPerson'];
type Copy = Schemas['VideoCopy'];

const ACCESS = ['everyone', 'chosen'] as const satisfies readonly Access['access'][];
/** What someone can have, so that they come here now. */
const OPENS: readonly Schemas['ProductTerms']['type'][] = [
  'membership',
  'pack',
  'drop_in',
  'course',
];
const COPY = 'copy';

export const readCopy = (typed: Typed, languages: readonly string[]): Record<string, Copy> =>
  readCopies(typed, { path: COPY, languages, title: 'title' }, (text) => ({
    title: text('title'),
    description: text('description'),
  }));

/** A description without a title would be lost, so it is said that the title is missing. */
export const needsOfCopy =
  (languages: readonly string[]) =>
  (typed: Typed): string[] => [
    `${COPY}.title`,
    ...languages
      .slice(1)
      .map((tag) => `${COPY}.${tag}`)
      .filter((fields) => typed.text(`${fields}.description`) !== '')
      .map((fields) => `${fields}.title`),
  ];

export function CopyFields({
  languages,
  now = {},
}: {
  languages: readonly string[];
  now?: Readonly<Record<string, Copy>>;
}) {
  const texts = useMessages().videosOfficePage;
  return (
    <InLanguages path={COPY} languages={languages}>
      {({ tag, fields, label }) => (
        <>
          <TextField name={`${fields}.title`} label={label(texts.name)} value={now[tag]?.title} />
          <LongTextField
            name={`${fields}.description`}
            label={label(texts.description)}
            value={now[tag]?.description}
          />
        </>
      )}
    </InLanguages>
  );
}

export const readAccess = (typed: Typed, people: readonly Named[] = []): Access => ({
  access: ACCESS.find((one) => one === typed.text('access')) ?? 'chosen',
  product_ids: typed.all('product_ids'),
  person_ids: people.map(({ person_id }) => person_id),
});

/** Who may watch: everyone, or whoever has one of these. */
export function AccessFields({
  now,
  onPick,
}: {
  now: Pick<Access, 'access' | 'product_ids'>;
  onPick?: (access: string) => void;
}) {
  const texts = useMessages().videosOfficePage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const [picked, setPicked] = useState<string>(now.access);
  const reading = useRead('/api/v1/products/office');
  return (
    <>
      <ChoicesField
        name="access"
        kind="one"
        label={texts.who}
        chosen={[now.access]}
        choices={ACCESS.map((one) => [one, texts.access[one]])}
        onPick={(access) => {
          setPicked(access);
          onPick?.(access);
        }}
      />
      {picked === 'chosen' && (
        <Shown reading={reading}>
          {({ items }) => {
            const opens = items.filter(({ terms }) => OPENS.includes(terms.type));
            return opens.length === 0 ? (
              <Note>{texts.noProducts}</Note>
            ) : (
              <ChoicesField
                name="product_ids"
                kind="any"
                label={texts.products}
                chosen={now.product_ids}
                choices={opens.map(({ product_id, copy }) => [
                  product_id,
                  inLanguage(copy, language, own)?.name ?? '…',
                ])}
              />
            );
          }}
        </Shown>
      )}
    </>
  );
}

/** Clients who may watch, each by name. It stands beside the form, as it searches with one of its own. */
export function People({
  people,
  onChange,
}: {
  people: readonly Named[];
  onChange: (people: readonly Named[]) => void;
}): ReactNode {
  const messages = useMessages();
  const texts = messages.videosOfficePage;
  const without = (id: string) => people.filter(({ person_id }) => person_id !== id);
  return (
    <Section title={texts.people}>
      <List>
        {people.map(({ person_id, name }) => (
          <Item
            key={person_id}
            actions={
              <Button
                quiet
                said={`${messages.remove}: ${name}`}
                onPress={() => {
                  onChange(without(person_id));
                }}
              >
                {messages.remove}
              </Button>
            }
          >
            {name}
          </Item>
        ))}
      </List>
      <PersonPicker
        label={texts.addPerson}
        onPick={(person) => {
          const { person_id } = person;
          onChange([...without(person_id), { person_id, name: fullName(person) }]);
        }}
      />
    </Section>
  );
}
