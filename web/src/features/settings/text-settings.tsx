import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Sender = Schemas['MerchantTexts'];
type Account = Schemas['TextAccount'];

/** The account at Twilio that sends the texts of each merchant. */
export function TextSettings() {
  const messages = useMessages();
  const texts = messages.textsPage;
  return (
    <Section title={messages.settingsPage.texts}>
      <p>{texts.mean}</p>
      <Shown reading={useRead('/api/v1/text-accounts')}>
        {({ items }) =>
          items.map((sender) => <OneSender key={sender.merchant_id} sender={sender} />)
        }
      </Shown>
    </Section>
  );
}

function OneSender({ sender }: { sender: Sender }) {
  const texts = useMessages().textsPage;
  const { account, merchant_name } = sender;
  if (account == null) {
    return (
      <>
        <h3>{merchant_name}</h3>
        <p>{texts.states.removed}</p>
        <p>{texts.needs}</p>
        <Row>
          <Connect sender={sender} label={texts.connect} />
        </Row>
      </>
    );
  }
  return (
    <>
      <h3>{merchant_name}</h3>
      <Standing account={account} />
      <Row>
        <ActButton
          path="/api/v1/text-accounts/check"
          input={{ connection_id: account.connection_id }}
        >
          {texts.check}
        </ActButton>
        <Limit account={account} />
        <Connect sender={sender} label={texts.newKeys} />
        <Disconnect connectionId={account.connection_id} />
      </Row>
    </>
  );
}

function Standing({ account }: { account: Account }) {
  const texts = useMessages().textsPage;
  const language = useLanguage();
  const count = (parts: number) => parts.toLocaleString(language);
  return (
    <List>
      <Item>
        {texts.states[account.state]}
        <Note>{texts.checkedAt(momentText(account.checked_at, language))}</Note>
      </Item>
      <Item>
        {texts.registration}
        <Note>{texts.registrations[account.registration]}</Note>
      </Item>
      <Item>
        {texts.answers}
        <Note>{account.hears ? texts.heard : texts.notHeard}</Note>
        {!account.hears && <code>{account.answers_at}</code>}
      </Item>
      <Item>
        {texts.used}: {texts.usedOf(count(account.used_parts), count(account.monthly_parts))}
        <Note>{texts.usedWhy}</Note>
      </Item>
    </List>
  );
}

function Connect({ sender, label }: { sender: Sender; label: string }) {
  const texts = useMessages().textsPage;
  return (
    <OpenForm label={label} title={sender.merchant_name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/text-accounts/connect"
          needs={() => ['account', 'key', 'secret', 'service']}
          read={(typed) => ({
            merchant_id: sender.merchant_id,
            account: typed.text('account'),
            key: typed.text('key'),
            secret: typed.text('secret'),
            service: typed.text('service'),
          })}
          submit={texts.connect}
          onDone={close}
          more={cancel}
        >
          <TextField
            name="account"
            label={texts.account}
            hint={texts.accountHint}
            autoComplete="off"
          />
          <TextField name="key" label={texts.key} hint={texts.keyHint} autoComplete="off" />
          <TextField
            name="secret"
            type="password"
            label={texts.secret}
            hint={texts.secretHint}
            autoComplete="off"
          />
          <TextField
            name="service"
            label={texts.service}
            hint={texts.serviceHint}
            autoComplete="off"
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Limit({ account }: { account: Account }) {
  const texts = useMessages().textsPage;
  return (
    <OpenForm label={texts.limit}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/text-accounts/limit"
          wholes={['monthly_parts']}
          read={(typed) => ({
            connection_id: account.connection_id,
            monthly_parts: typed.number('monthly_parts'),
          })}
          onDone={close}
          more={cancel}
        >
          <TextField
            name="monthly_parts"
            type="number"
            label={texts.limitField}
            hint={texts.limitHint}
            value={account.monthly_parts}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Disconnect({ connectionId }: { connectionId: string }) {
  const texts = useMessages().textsPage;
  return (
    <OpenForm label={texts.disconnect}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/text-accounts/disconnect"
          read={() => ({ connection_id: connectionId })}
          submit={texts.disconnect}
          onDone={close}
          more={cancel}
        >
          <p>{texts.disconnectWhy}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}
