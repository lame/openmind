import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { TextField } from '../../parts/form.tsx';
import { Alert, Code, Note, Row } from '../../ui/page.tsx';

type Notices = Schemas['OldNotices'];

/** What the old system tells by itself about bookings and cancels. */
export function Notices({ importId, notices }: { importId: string; notices: Notices }) {
  const texts = useMessages().importPage;
  return (
    <>
      <h3>{texts.noticesTitle}</h3>
      <Note>{texts.noticesWhy}</Note>
      <Note>{texts.noticesAddress}</Note>
      <Code>{notices.address}</Code>
      <CopyButton text={notices.address} label={texts.copyAddress} />
      {notices.has_key ? (
        <Hears importId={importId} notices={notices} />
      ) : (
        <Waits importId={importId} />
      )}
    </>
  );
}

function Waits({ importId }: { importId: string }) {
  const texts = useMessages().importPage;
  return (
    <>
      <Note>{texts.noticesEvents}</Note>
      <Note>{texts.noticesKeyOnce}</Note>
      <KeyForm importId={importId} label={texts.enterSignatureKey} />
    </>
  );
}

function Hears({ importId, notices }: { importId: string; notices: Notices }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  const last = notices.last_at;
  return (
    <>
      <Note>{last == null ? texts.noNoticeYet : texts.lastNotice(momentText(last, language))}</Note>
      <Note>{texts.noticesCompared(notices.compared, notices.differed)}</Note>
      {notices.unheard > 0 && <Note>{texts.unheard(notices.unheard)}</Note>}
      {notices.unread > 0 && <Note>{texts.unread(notices.unread, notices.unread_fields)}</Note>}
      {notices.is_quiet && <Alert>{texts.noticesQuiet}</Alert>}
      <Row>
        <KeyForm importId={importId} label={texts.changeKey} />
        <StopListening importId={importId} />
      </Row>
    </>
  );
}

function KeyForm({ importId, label }: { importId: string; label: string }) {
  const texts = useMessages().importPage;
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/notices"
          submit={label}
          needs={() => ['key']}
          read={(typed) => ({ import_id: importId, key: typed.text('key') })}
          onDone={close}
          more={cancel}
        >
          <TextField name="key" type="password" label={texts.signatureKey} autoComplete="off" />
        </ActForm>
      )}
    </OpenForm>
  );
}

function StopListening({ importId }: { importId: string }) {
  const texts = useMessages().importPage;
  return (
    <OpenForm label={texts.stopListening}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/notices"
          submit={texts.stopListening}
          read={() => ({ import_id: importId, key: null })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.stopListeningWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}
