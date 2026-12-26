import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';

type AppInfo = Schemas['AppInfo'];

/** The name under which this tab keeps what finishes a visit to a provider. */
export const KEPT = 'connect-app';

/** The same for every app. What differs is what the server says of it, and its words. */
export function ConnectionSettings() {
  const texts = useMessages().connectionsPage;
  return (
    <>
      <Section title={texts.title}>
        <p>{texts.why}</p>
        <Shown reading={useRead('/api/v1/connections')}>
          {({ items, return_address }) => (
            <List>
              {items.map((info) => (
                <OneApp key={info.app} info={info} returnAddress={return_address} />
              ))}
            </List>
          )}
        </Shown>
      </Section>
      <Elsewhere />
    </>
  );
}

function OneApp({ info, returnAddress }: { info: AppInfo; returnAddress: string }) {
  const texts = useMessages().connectionsPage;
  const { connection, registered } = info;
  const needsPerson =
    connection != null && (connection.state !== 'working' || connection.newer_version);
  return (
    <Item
      actions={
        <>
          {registered && connection == null && (
            <Connect info={info} label={texts.connect} said={texts.connectTo(info.name)} />
          )}
          {registered && needsPerson && (
            <Connect info={info} label={texts.again} said={texts.againTo(info.name)} />
          )}
          {!registered && <HowTo info={info} returnAddress={returnAddress} />}
          {connection != null && <Disconnect name={info.name} id={connection.connection_id} />}
        </>
      }
    >
      {info.name}
      <Note>{texts.gives[info.app]}</Note>
      <State info={info} />
    </Item>
  );
}

function State({ info: { connection, registered, provider_name } }: { info: AppInfo }) {
  const texts = useMessages().connectionsPage;
  const language = useLanguage();
  if (connection == null) {
    return <Note>{registered ? texts.notConnected : texts.needsApp(provider_name)}</Note>;
  }
  const { account, last_ok_at, newer_version, trouble } = connection;
  const isNew = last_ok_at == null && trouble == null;
  return (
    <>
      <Note>{texts.account(account)}</Note>
      {isNew && <Note>{texts.begins}</Note>}
      {trouble != null && <p role="status">{texts.trouble[trouble]}</p>}
      {trouble != null && last_ok_at != null && (
        <Note>{texts.lastWorked(momentText(last_ok_at, language))}</Note>
      )}
      {newer_version && <Note>{texts.newer}</Note>}
    </>
  );
}

function Connect({ info, label, said }: { info: AppInfo; label: string; said: string }) {
  const { kept, leave } = usePlatform();
  const starting = useAct('/api/v1/connections/start');
  const go = async () => {
    const started = await starting.act({ apps: [info.app] });
    if (started.type === 'ok') {
      kept.put(KEPT, started.value.browser_secret);
      leave(started.value.address);
    }
  };
  return (
    <>
      <Button busy={starting.busy} said={said} onPress={() => void go()}>
        {label}
      </Button>
      <Failed failure={starting.failure} />
    </>
  );
}

function Disconnect({ name, id }: { name: string; id: string }) {
  const texts = useMessages().connectionsPage;
  return (
    <OpenForm
      label={texts.disconnect}
      said={texts.disconnectFrom(name)}
      title={texts.disconnectFrom(name)}
    >
      {(close, cancel) => (
        <ActForm
          path="/api/v1/connections/disconnect"
          read={() => ({ connection_id: id })}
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
          <p>
            <Link to="/settings/variables" hash={`${info.provider.toUpperCase()}_APP_ID`}>
              {texts.enterIt}
            </Link>
          </p>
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
        {can(me, 'marketing.edit') && (
          <Item>
            <Link to="/marketing/channels">{texts.networks}</Link>
          </Item>
        )}
      </List>
    </Section>
  );
}
