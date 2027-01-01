import type { ReactNode } from 'react';
import type { ActInput, ActPath, Schemas } from '../api/client.ts';
import { useMessages } from '../i18n/context.ts';
import { Item, List, Row } from '../ui/page.tsx';
import { ActForm } from './act.tsx';
import { TextField } from './form.tsx';

/** The words that one erasing dialog says about what happens. */
export interface EraseWords {
  readonly first: string;
  readonly goesTitle: string;
  readonly goes: string;
  readonly goesServices: string;
  readonly staysTitle: string;
  readonly stays: string;
  readonly knowsTitle: string;
  readonly knows: readonly string[];
  readonly mentions?: string | undefined;
  readonly noUndo: string;
  readonly typeName: (name: string) => string;
  readonly erase: string;
}

/** What has to be settled first, or what erasing does, and the form that confirms it. */
export function EraseForm<Path extends ActPath>({
  path,
  words,
  unsettledTexts,
  name,
  unsettled,
  mentions,
  read,
  onDone,
  more,
}: {
  path: Path;
  words: EraseWords;
  unsettledTexts: Readonly<Record<Schemas['Unsettled'], string>>;
  name: string;
  unsettled: readonly Schemas['Unsettled'][];
  mentions?: readonly Schemas['Mention'][];
  read: (typedName: string) => ActInput<Path>;
  onDone: () => void;
  more?: ReactNode;
}) {
  if (unsettled.length > 0) {
    return (
      <>
        <p>{words.first}</p>
        <List>
          {unsettled.map((one) => (
            <Item key={one}>{unsettledTexts[one]}</Item>
          ))}
        </List>
        <Row>{more}</Row>
      </>
    );
  }
  return (
    <>
      <WhatHappens words={words} />
      {mentions !== undefined && mentions.length > 0 && (
        <Mentions words={words} mentions={mentions} />
      )}
      <ActForm
        path={path}
        read={(typed) => read(typed.text('typed_name'))}
        needs={() => ['typed_name']}
        submit={words.erase}
        onDone={onDone}
        more={more}
      >
        <p>{words.noUndo}</p>
        <TextField name="typed_name" required label={words.typeName(name)} autoComplete="off" />
      </ActForm>
    </>
  );
}

function WhatHappens({ words }: { words: EraseWords }) {
  return (
    <>
      <h3>{words.goesTitle}</h3>
      <p>{words.goes}</p>
      <p>{words.goesServices}</p>
      <h3>{words.staysTitle}</h3>
      <p>{words.stays}</p>
      <h3>{words.knowsTitle}</h3>
      <List>
        {words.knows.map((one) => (
          <Item key={one}>{one}</Item>
        ))}
      </List>
    </>
  );
}

function Mentions({
  words,
  mentions,
}: {
  words: EraseWords;
  mentions: readonly Schemas['Mention'][];
}) {
  const labels = useMessages().erasingPage.mentions;
  return (
    <>
      <p>{words.mentions}</p>
      <List>
        {mentions.map((one, at) => (
          <Item key={`${one.in}-${at}`}>
            {labels[one.in]}: {one.about}
          </Item>
        ))}
      </List>
    </>
  );
}
