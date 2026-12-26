import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useSendTable } from '../../api/hooks.ts';
import { csvOf } from '../../domain/csv.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { Failed, SelectField } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { FileInput, FormBody } from '../../ui/field.tsx';
import { Button, Dialog, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { LayoutForm } from './layout-form.tsx';

type Import = Schemas['ImportInfo'];
type ImportFile = Schemas['ImportFileInfo'];
type Template = Schemas['ImportTemplate'];

/** The files of the old system, and what each is about. */
export function Files({ known, templates }: { known: Import; templates: readonly Template[] }) {
  const texts = useMessages().importPage;
  const isWaiting = known.busy == null;
  const hasNew = known.files.some(({ read }) => !read);
  return (
    <Section title={texts.files}>
      <Note>{texts.filesWhy}</Note>
      {known.files.length === 0 && <Note>{texts.noFiles}</Note>}
      <List>
        {known.files.map((file) => (
          <OneFile key={file.file_id} file={file} isWaiting={isWaiting} templates={templates} />
        ))}
      </List>
      {isWaiting && (
        <Row>
          <AddFile importId={known.import_id} />
          <OpenForm isShow label={texts.templates}>
            {(_, close) => (
              <>
                <Note>{texts.templatesWhy}</Note>
                <Templates templates={templates} />
                {close}
              </>
            )}
          </OpenForm>
        </Row>
      )}
      {isWaiting && hasNew && <ReadFiles known={known} />}
    </Section>
  );
}

/** What a file is, in a few words. */
function useStanding({ complete, headers, read, layout, rows_read }: ImportFile): string {
  const texts = useMessages().importPage;
  if (!complete) {
    return texts.halfHere;
  }
  if (headers.length === 0) {
    return texts.noTable;
  }
  if (layout == null) {
    return texts.waits;
  }
  const part = texts.parts[layout.part];
  return read ? texts.wasRead(part, rows_read) : texts.ready(part);
}

function OneFile({
  file,
  isWaiting,
  templates,
}: {
  file: ImportFile;
  isWaiting: boolean;
  templates: readonly Template[];
}) {
  const messages = useMessages();
  const texts = messages.importPage;
  const { file_id, name, headers, complete } = file;
  return (
    <Item
      actions={
        isWaiting &&
        !file.read && (
          <>
            {complete && headers.length > 0 && (
              <OpenForm label={texts.sayWhat} said={`${texts.sayWhat}: ${name}`} title={name}>
                {(close, cancel) => (
                  <LayoutForm file={file} templates={templates} onDone={close} cancel={cancel} />
                )}
              </OpenForm>
            )}
            <ActButton
              path="/api/v1/imports/files/set"
              input={{ file_id, layout: null }}
              said={`${messages.remove}: ${name}`}
            >
              {messages.remove}
            </ActButton>
          </>
        )
      }
    >
      {name}
      <Note>{useStanding(file)}</Note>
    </Item>
  );
}

function AddFile({ importId }: { importId: string }) {
  const texts = useMessages().importPage;
  const [isAdding, setIsAdding] = useState(false);
  return (
    <>
      <Button
        quiet
        onPress={() => {
          setIsAdding(true);
        }}
      >
        {texts.addFile}
      </Button>
      {isAdding && (
        <SendForm
          importId={importId}
          close={() => {
            setIsAdding(false);
          }}
        />
      )}
    </>
  );
}

/** It stays open while something is on its way, or nobody would hear how it went. */
function SendForm({ importId, close }: { importId: string; close: () => void }) {
  const messages = useMessages();
  const texts = messages.importPage;
  const { send, sent, busy, failure } = useSendTable(importId);
  const [wrong, setWrong] = useState<string>();
  const start = async (file: File | undefined) => {
    const isSheet = file !== undefined && /\.(xlsx?|numbers|ods|zip|pdf)$/i.test(file.name);
    setWrong(isSheet ? texts.notCsv : file ? undefined : texts.noFile);
    if (file !== undefined && !isSheet && (await send(file))) {
      close();
    }
  };
  const leave = () => {
    if (!busy) {
      close();
    }
  };
  return (
    <Dialog title={texts.addFile} onClose={leave}>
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
            accept=".csv,.txt,.tsv,text/csv"
            wrong={wrong}
          />
        </FormBody>
        {sent !== null && <p role="status">{texts.sent(Math.round(sent * 100))}</p>}
        <Failed failure={failure} />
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

function ReadFiles({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  return (
    <ActForm
      path="/api/v1/imports/run"
      submit={texts.readThem}
      marks={{ files: ['visits_taken_when_booked'] }}
      read={(typed) => ({
        import_id: known.import_id,
        work: 'read',
        visits_taken_when_booked: typed.text('visits_taken_when_booked') === 'yes',
      })}
    >
      <SelectField
        name="visits_taken_when_booked"
        label={texts.takenWhenBooked}
        hint={texts.takenHint}
        value={known.visits_taken_when_booked ? 'yes' : 'no'}
        choices={[
          ['yes', texts.takenChoices.yes],
          ['no', texts.takenChoices.no],
        ]}
      />
    </ActForm>
  );
}

/** Empty tables with our own names for the columns, which are always understood. */
function Templates({ templates }: { templates: readonly Template[] }) {
  const texts = useMessages().importPage;
  const { saveText } = usePlatform();
  return (
    <List>
      {templates.map(({ part, fields }) => (
        <Item key={part}>
          <Button
            quiet
            onPress={() => {
              saveText(csvOf([fields.map(({ field }) => field)]), `${part}.csv`);
            }}
          >
            {texts.parts[part]}
          </Button>
        </Item>
      ))}
    </List>
  );
}
