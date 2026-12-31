import type { Schemas } from '../api/client.ts';
import { useAct } from '../api/hooks.ts';
import { momentText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';
import { Button, Note } from '../ui/page.tsx';
import { ActForm, OpenForm } from './act.tsx';
import { Failed } from './form.tsx';

/** The name under which this tab keeps what finishes a visit to a provider. */
export const KEPT = 'connect-app';
/** And from which page it began. */
export const KEPT_FROM = 'connect-from';
export type ConnectedFrom = 'apps' | 'week';

/** Goes to the provider, where the person says yes. */
export function ConnectApp({
  app,
  from,
  label,
  said,
}: {
  app: Schemas['LinkedApp'];
  /** Where they come back to. */
  from: ConnectedFrom;
  label: string;
  said?: string;
}) {
  const { kept, leave } = usePlatform();
  const starting = useAct('/api/v1/connections/start');
  const go = async () => {
    const started = await starting.act({ apps: [app] });
    if (started.type === 'ok') {
      kept.put(KEPT, started.value.browser_secret);
      kept.put(KEPT_FROM, from);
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

/** What goes wrong with an app, and what a person can do about it. */
export function ConnectionTrouble({
  app,
  trouble,
  lastOk,
}: {
  app: Schemas['LinkedApp'];
  trouble: Schemas['LinkTrouble'];
  lastOk: string | null | undefined;
}) {
  const texts = useMessages().connectionsPage;
  const language = useLanguage();
  const help = trouble === 'refused' ? texts.refusedHelp[app] : null;
  return (
    <>
      <p role="status">{texts.trouble[trouble]}</p>
      {help != null && <Note>{help}</Note>}
      {lastOk != null && <Note>{texts.lastWorked(momentText(lastOk, language))}</Note>}
    </>
  );
}

export function DisconnectApp({
  name,
  provider,
  id,
}: {
  name: string;
  provider: Schemas['AppProvider'];
  id: string;
}) {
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
          <p>{texts.disconnectWhy[provider]}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}
