import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { SERVICES } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Facts, Note, Row, Section } from '../../ui/page.tsx';

type Account = Schemas['Account'];

/** How a client signs in, and what staff can do about it. */
export function SignInOf({ person, worksHere }: { person: string; worksHere: boolean }) {
  const texts = useMessages().accountsPage;
  return (
    <Section title={texts.section}>
      <Shown reading={useRead('/api/v1/accounts/one', { person_id: person })}>
        {(account) =>
          account.may_change ? (
            <>
              {account.blocked != null && <Blocked block={account.blocked} />}
              <Ways account={account} />
              <Changes account={account} worksHere={worksHere} />
            </>
          ) : (
            <Note>{texts.staffOnly}</Note>
          )
        }
      </Shown>
    </Section>
  );
}

function Blocked({ block }: { block: Schemas['AccountBlock'] }) {
  const texts = useMessages().accountsPage;
  const at = momentText(block.at, useLanguage());
  return (
    <Alert>
      {block.by === '' ? texts.blockedAt(at) : texts.blockedBy(block.by, at)} {block.reason}
    </Alert>
  );
}

function Ways({ account }: { account: Account }) {
  const { accountsPage: texts, accountPage } = useMessages();
  const language = useLanguage();
  const { sessions, last_seen_at } = account;
  const ways = [
    ...account.emails,
    ...(account.has_password ? [texts.password] : []),
    ...account.services.map((service) => SERVICES[service]),
    ...account.second_ways.map((way) => texts.secondWays[way]),
  ];
  const places = [
    ...sessions.items.map((one) => accountPage.clients[one.client]),
    ...sessions.sites.map(({ host }) => host),
  ];
  return (
    <>
      <Facts
        facts={[
          ...(ways.length === 0 ? [] : [[texts.ways, ways.join(', ')] as const]),
          [texts.signedInAt, places.length === 0 ? texts.nowhere : places.join(', ')],
        ]}
      />
      {account.emails.length === 0 && <Note>{texts.noWay}</Note>}
      <Note>
        {last_seen_at == null ? texts.never : texts.lastSeen(momentText(last_seen_at, language))}
      </Note>
    </>
  );
}

function Changes({ account, worksHere }: { account: Account; worksHere: boolean }) {
  const texts = useMessages().accountsPage;
  const { person_id, sessions, second_ways, blocked } = account;
  const isIn = sessions.items.length + sessions.sites.length > 0;
  return (
    <Row>
      {isIn && (
        <OpenForm label={texts.signOut}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/accounts/sign-out"
              read={() => ({ person_id })}
              submit={texts.signOut}
              onDone={close}
              more={cancel}
            >
              <p>{texts.signsOut}</p>
            </ActForm>
          )}
        </OpenForm>
      )}
      {/* A colleague's email may have been typed wrong, and then it is done again. */}
      {(worksHere || second_ways.length > 0) && (
        <OpenForm label={texts.reset}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/accounts/reset-second-factor"
              read={(typed) => ({ person_id, email: worksHere ? typed.text('email') : null })}
              submit={texts.resetNow}
              onDone={close}
              more={cancel}
            >
              <p>{worksHere ? texts.resetsColleague : texts.resets}</p>
              {worksHere && (
                <TextField
                  name="email"
                  type="email"
                  required
                  label={texts.ownEmail}
                  hint={texts.ownEmailHint}
                />
              )}
              {worksHere && <Note>{texts.resetIsStuck}</Note>}
            </ActForm>
          )}
        </OpenForm>
      )}
      {blocked == null ? (
        <OpenForm label={texts.block}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/accounts/block"
              read={(typed) => ({ person_id, reason: typed.text('reason') })}
              submit={texts.block}
              onDone={close}
              more={cancel}
            >
              <p>{texts.blocks}</p>
              <LongTextField name="reason" required label={texts.reason} hint={texts.reasonHint} />
            </ActForm>
          )}
        </OpenForm>
      ) : (
        <ActButton path="/api/v1/accounts/allow" input={{ person_id }}>
          {texts.allow}
        </ActButton>
      )}
    </Row>
  );
}
