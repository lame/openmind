import { type ReactNode, useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useRead, useSendFile } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { Failed, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { FileInput, FormBody } from '../../ui/field.tsx';
import { Thumb } from '../../ui/media.tsx';
import { Alert, Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import type { Media } from './facts.ts';

const KINDS = 'image/jpeg,image/png,image/webp,video/mp4,video/quicktime';
const PEOPLE = [
  'not_asked_yet',
  'agreed',
  'nobody',
] as const satisfies readonly Schemas['PeopleShown'][];

export function MediaTab() {
  const texts = useMessages().marketingPage;
  return (
    <Section title={texts.media}>
      <OpenForm label={texts.add}>
        {(close, cancel) => <AddFile close={close} cancel={cancel} />}
      </OpenForm>
      <Shown reading={useRead('/api/v1/marketing/media')}>
        {({ items }) => (
          <>
            {items.length === 0 && <p>{texts.noMedia}</p>}
            <List>
              {items.map((medium) => (
                <OneMedium key={medium.media_id} medium={medium} />
              ))}
            </List>
          </>
        )}
      </Shown>
    </Section>
  );
}

/** Whether the server read the file and does not want it. */
const isRefused = (failure: Failure | undefined): boolean =>
  failure?.type === 'problem' &&
  (failure.problem.fields ?? []).some(({ field }) => ['picture', 'clip', 'bytes'].includes(field));

const withoutEnding = (name: string): string => name.replace(/\.[^.]*$/, '').slice(0, 80);

function AddFile({ close, cancel }: { close: () => void; cancel: ReactNode }) {
  const texts = useMessages().marketingPage;
  const { send, sent, busy, failure } = useSendFile();
  const [isMissing, setIsMissing] = useState(false);
  const start = async (file: File | undefined) => {
    if (file === undefined) {
      setIsMissing(true);
      return;
    }
    setIsMissing(false);
    if (await send({ title: withoutEnding(file.name) || texts.file, file })) {
      close();
    }
  };
  return (
    <form
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        void start(event.currentTarget.querySelector('input')?.files?.[0]);
      }}
    >
      <FormBody>
        <FileInput
          name="file"
          label={texts.file}
          hint={texts.fileHint}
          accept={KINDS}
          wrong={isMissing ? texts.noFile : undefined}
        />
      </FormBody>
      {sent !== null && <p role="status">{texts.sent(Math.round(sent * 100))}</p>}
      {isRefused(failure) ? <Alert>{texts.notTaken}</Alert> : <Failed failure={failure} />}
      <Row>
        <Button busy={busy}>{texts.send}</Button>
        {!busy && cancel}
      </Row>
    </form>
  );
}

function OneMedium({ medium }: { medium: Media }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { media_id, title, alt_text, people, credit, seconds, version } = medium;
  const facts = [
    `${texts.people}: ${texts.peoples[people]}`,
    ...(alt_text === '' ? [texts.notDescribed] : []),
    ...(seconds == null ? [] : [texts.seconds(seconds)]),
    ...(credit === '' ? [] : [`${texts.credit}: ${credit}`]),
  ];
  return (
    <Item
      actions={
        <>
          <OpenForm label={texts.describe} title={title}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/marketing/media/change"
                read={(typed) => ({
                  media_id,
                  version,
                  title: typed.text('title'),
                  alt_text: typed.text('alt_text'),
                  people: PEOPLE.find((one) => one === typed.text('people')) ?? 'not_asked_yet',
                  credit: typed.text('credit'),
                })}
                onDone={close}
                more={cancel}
              >
                <Thumb medium={medium} large />
                <TextField name="title" label={texts.name} value={title} />
                <LongTextField name="alt_text" label={texts.altText} value={alt_text} />
                <SelectField
                  name="people"
                  label={texts.people}
                  value={people}
                  choices={PEOPLE.map((one) => [one, texts.peoples[one]])}
                />
                <TextField name="credit" label={texts.credit} value={credit} />
              </ActForm>
            )}
          </OpenForm>
          <ActButton path="/api/v1/marketing/media/remove" input={{ media_id }}>
            {messages.remove}
          </ActButton>
        </>
      }
    >
      <Thumb medium={medium} />
      <strong>{title}</strong>
      <Note>{facts.join(' · ')}</Note>
    </Item>
  );
}
