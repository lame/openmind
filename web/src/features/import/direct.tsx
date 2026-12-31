import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';
import { Notices } from './notices.tsx';

type Import = Schemas['ImportInfo'];

/** The old system is read without files, once someone lets us in there. */
export function Direct({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  if (known.direct === 'files_only') {
    return null;
  }
  const { account, fetched_at: last } = known;
  return (
    <Section title={texts.direct(texts.sources[known.source])}>
      <Note>{texts.directWhy}</Note>
      {account != null && <Note>{texts.connectedTo(account.site)}</Note>}
      {account?.needs_sign_in === true && <Note>{texts.signInThere}</Note>}
      {last != null && <Note>{texts.lastRead(momentText(last, language))}</Note>}
      {account != null && <Notices importId={known.import_id} notices={account.notices} />}
      {known.direct === 'needs_key' ? <NeedsKey /> : <Doors known={known} />}
    </Section>
  );
}

function NeedsKey() {
  const texts = useMessages().importPage;
  return (
    <>
      <Note>{texts.needsKey}</Note>
      <Link to="/settings/variables" hash="MINDBODY_APP_KEY">
        {texts.enterKey}
      </Link>
    </>
  );
}

/** What can be done with the account now. */
function Doors({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const { account } = known;
  const isThere = account != null;
  const canRead = isThere && !account.needs_sign_in && known.busy == null;
  const isAgain = known.fetched_at != null;
  return (
    <Row>
      {canRead && (
        <Read known={known} work="fetch" label={isAgain ? texts.readNew : texts.readAll} />
      )}
      {canRead && isAgain && <Read known={known} work="fetch_all" label={texts.readAllAgain} />}
      <Connect known={known} label={isThere ? texts.connectAgain : texts.connect} />
      {isThere && <Disconnect known={known} />}
    </Row>
  );
}

function Read({
  known,
  work,
  label,
}: {
  known: Import;
  work: 'fetch' | 'fetch_all';
  label: string;
}) {
  return (
    <ActButton
      path="/api/v1/imports/run"
      input={{ import_id: known.import_id, work, visits_taken_when_booked: null }}
    >
      {label}
    </ActButton>
  );
}

function Connect({ known, label }: { known: Import; label: string }) {
  const texts = useMessages().importPage;
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/connect"
          submit={texts.connect}
          read={(typed) => ({
            import_id: known.import_id,
            site: typed.text('site'),
            user: typed.text('user'),
            password: typed.text('password'),
            country_code: typed.maybe('country_code'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.connectWhy}</Note>
          <TextField
            name="site"
            label={texts.site}
            hint={texts.siteHint}
            value={known.account?.site}
            autoComplete="off"
          />
          <TextField name="user" label={texts.user} hint={texts.userHint} autoComplete="off" />
          <TextField
            name="password"
            type="password"
            label={texts.password}
            hint={texts.passwordHint}
            autoComplete="off"
          />
          <TextField
            name="country_code"
            inputMode="numeric"
            label={texts.countryCode}
            hint={texts.countryCodeHint}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Disconnect({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  return (
    <OpenForm label={texts.disconnect}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/disconnect"
          submit={texts.disconnect}
          read={() => ({ import_id: known.import_id })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.disconnectWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}
