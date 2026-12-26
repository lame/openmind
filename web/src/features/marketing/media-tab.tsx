import { type ReactNode, useState } from 'react';
import type { Failure, Schemas } from '../../api/client.ts';
import { useRead, useSendFile } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Failed, LongTextField, SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { FileInput, FormBody } from '../../ui/field.tsx';
import { Thumb } from '../../ui/media.tsx';
import { Alert, Button, Dialog, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import type { Media } from './facts.ts';

const KINDS = 'image/jpeg,image/png,image/webp,video/mp4,video/quicktime';
const PEOPLE = [
  'not_asked_yet',
  'agreed',
  'nobody',
] as const satisfies readonly Schemas['PeopleShown'][];

export function MediaTab() {
  const texts = useMessages().marketingPage;
  const [isAdding, setIsAdding] = useState(false);
  return (
    <Section title={texts.media}>
      <Button
        quiet
        onPress={() => {
          setIsAdding(true);
        }}
      >
        {texts.add}
      </Button>
      {isAdding && (
        <AddFile
          close={() => {
            setIsAdding(false);
          }}
        />
      )}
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

/** The server has the same limits. */
const mostBytes = ({ type }: File): number =>
  type.startsWith('video/') ? 500_000_000 : 10 * 1024 * 1024;

const withoutEnding = (name: string): string => name.replace(/\.[^.]*$/, '').slice(0, 80);

function NotSent({ failure }: { failure: Failure | undefined }) {
  const texts = useMessages().marketingPage;
  if (isRefused(failure)) {
    return <Alert>{texts.notTaken}</Alert>;
  }
  const isStoring = failure?.type === 'problem' && failure.problem.code === 'wrong_moment';
  return isStoring ? <Alert>{texts.stillStoring}</Alert> : <Failed failure={failure} />;
}

function AddFile({ close }: { close: () => void }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { send, sent, busy, failure } = useSendFile();
  const [wrong, setWrong] = useState<string>();
  const start = async (file: File | undefined) => {
    const isTooLarge = file !== undefined && file.size > mostBytes(file);
    setWrong(isTooLarge ? messages.problems.too_large : file ? undefined : texts.noFile);
    if (file === undefined || isTooLarge) {
      return;
    }
    if (await send({ title: withoutEnding(file.name) || texts.file, file })) {
      close();
    }
  };
  // It stays open while something is on its way, or nobody would hear how it went.
  const leave = () => {
    if (!busy) {
      close();
    }
  };
  return (
    <Dialog title={texts.add} onClose={leave}>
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
            wrong={wrong}
          />
        </FormBody>
        {sent !== null && <p role="status">{texts.sent(Math.round(sent * 100))}</p>}
        <NotSent failure={failure} />
        <Row>
          <Button busy={busy}>{texts.send}</Button>
          {!busy && (
            <Button quiet onPress={close}>
              {messages.cancel}
            </Button>
          )}
        </Row>
      </form>
    </Dialog>
  );
}

function OneMedium({ medium }: { medium: Media }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { media_id, title, alt_text, people, credit, seconds } = medium;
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
          <OpenForm label={texts.describe} said={`${texts.describe}: ${title}`} title={title}>
            {(close, cancel) => <Describe medium={medium} close={close} cancel={cancel} />}
          </OpenForm>
          <OpenForm label={messages.remove} said={`${messages.remove}: ${title}`} title={title}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/marketing/media/remove"
                submit={messages.remove}
                read={() => ({ media_id })}
                onDone={close}
                more={cancel}
              >
                <p>{texts.reallyRemove}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      <Thumb medium={medium} />
      <strong>{title}</strong>
      <Note>{facts.join(' · ')}</Note>
    </Item>
  );
}

function Describe({
  medium: given,
  close,
  cancel,
}: {
  medium: Media;
  close: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().marketingPage;
  // What a colleague saves meanwhile must not pass for something this person saw.
  const [medium] = useState(given);
  const { media_id, title, alt_text, people, credit, version } = medium;
  return (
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
  );
}
