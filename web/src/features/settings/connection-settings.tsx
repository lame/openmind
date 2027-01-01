import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { ConnectApp, ConnectionTrouble, DisconnectApp } from '../../parts/connection.tsx';
import { TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Onward, Section } from '../../ui/page.tsx';

type AppInfo = Schemas['AppInfo'];

/** The same for every app. What differs is what the server says of it, and its words. */
export function ConnectionSettings() {
  const texts = useMessages().connectionsPage;
  return (
    <>
      <Section title={texts.title}>
        <p>{texts.why}</p>
        <Shown reading={useRead('/api/v1/connections')}>
          {({ items, return_address, is_test }) => (
            <>
              {is_test && <p role="note">{texts.isTest}</p>}
              <List>
                {items.map((info) => (
                  <OneApp key={info.app} info={info} returnAddress={return_address} />
                ))}
              </List>
            </>
          )}
        </Shown>
      </Section>
      <Elsewhere />
    </>
  );
}

function OneApp({ info, returnAddress }: { info: AppInfo; returnAddress: string }) {
  const texts = useMessages().connectionsPage;
  const { connection } = info;
  return (
    <Item
      actions={
        <>
          <WaysIn info={info} />
          {!info.registered && <HowTo info={info} returnAddress={returnAddress} />}
          {connection != null && (
            <DisconnectApp
              name={info.name}
              provider={info.provider}
              id={connection.connection_id}
            />
          )}
        </>
      }
    >
      {info.name}
      <Note>{texts.gives[info.app]}</Note>
      <State info={info} />
    </Item>
  );
}

/** Nothing for an app that works and has nothing new. */
function WaysIn({ info }: { info: AppInfo }) {
  const texts = useMessages().connectionsPage;
  const { connection, registered, takes_key } = info;
  const isFirst = connection == null;
  if (!isFirst && connection.state === 'working' && !connection.newer_version) {
    return null;
  }
  const words = isFirst
    ? { label: texts.connect, said: texts.connectTo(info.name) }
    : { label: texts.again, said: texts.againTo(info.name) };
  return (
    <>
      {registered && <ConnectApp app={info.app} from="apps" {...words} />}
      {takes_key && <WithKey info={info} />}
    </>
  );
}

function State({ info }: { info: AppInfo }) {
  const { connection, registered, provider_name, takes_key } = info;
  const texts = useMessages().connectionsPage;
  if (connection == null) {
    return (
      <Note>{registered || takes_key ? texts.notConnected : texts.needsApp(provider_name)}</Note>
    );
  }
  const { account, last_ok_at, newer_version, trouble } = connection;
  return (
    <>
      <Note>{texts.account(account)}</Note>
      {last_ok_at == null && trouble == null && <Note>{texts.begins}</Note>}
      {trouble != null && (
        <ConnectionTrouble app={info.app} trouble={trouble} lastOk={last_ok_at} />
      )}
      {newer_version && <Note>{texts.newer}</Note>}
    </>
  );
}

/** For a provider that lets people make a key themselves. Then nothing has to be registered. */
function WithKey({ info }: { info: AppInfo }) {
  const texts = useMessages().connectionsPage;
  return (
    <OpenForm label={texts.key} said={`${texts.key}: ${info.name}`} title={texts.keyFor(info.name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/connections/key"
          read={(typed) => ({ app: info.app, key: typed.text('key') })}
          submit={texts.connect}
          onDone={close}
          more={cancel}
        >
          <p>{texts.keySteps[info.provider]}</p>
          <TextField
            name="key"
            required
            type="password"
            label={texts.keyField}
            autoComplete="off"
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function HowTo({ info, returnAddress }: { info: AppInfo; returnAddress: string }) {
  const texts = useMessages().connectionsPage;
  return (
    <OpenForm label={texts.how} title={texts.howFor(info.provider_name)} isShow>
      {(_, close) => (
        <>
          <ol>
            {texts.steps[info.provider].map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          <p>
            {texts.returnAddress}: <code>{returnAddress}</code>
          </p>
          <Onward>
            <Link to="/settings/variables" hash={`${info.provider.toUpperCase()}_APP_ID`}>
              {texts.enterIt}
            </Link>
          </Onward>
          {close}
        </>
      )}
    </OpenForm>
  );
}

/** Those that need more than a yes have a page of their own. */
function Elsewhere() {
  const texts = useMessages().connectionsPage;
  const me = useMe();
  return (
    <Section title={texts.elsewhere}>
      <List>
        <Item>
          <Link to="/settings/payments">{texts.stripe}</Link>
        </Item>
        <Item>
          <Link to="/settings/texts">{texts.twilio}</Link>
        </Item>
        {can(me, 'marketing.edit') && (
          <Item>
            <Link to="/marketing/channels">{texts.networks}</Link>
          </Item>
        )}
      </List>
    </Section>
  );
}
