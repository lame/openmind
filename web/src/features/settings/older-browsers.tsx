import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';

type Use = Schemas['BrowserUse'];
type Kind = Schemas['BrowserOf'];

const DAYS = 30;
const KINDS: readonly Kind[] = ['staff', 'client', 'visitor'];

/** How many browsers are too old for a connection that stays private, and what becomes of clients. */
export function OlderBrowsers() {
  const texts = useMessages().settingsPage;
  return (
    <Section title={texts.oldBrowsers}>
      <Note>{texts.oldBrowsersWhy}</Note>
      <Shown reading={useRead('/api/v1/browsers', { days: DAYS })}>
        {(use) => (
          <>
            <Counts items={use.items} />
            <Rule clients={use.clients} />
          </>
        )}
      </Shown>
    </Section>
  );
}

function sumsOf(items: Use['items'], kind: Kind) {
  const own = items.filter((day) => day.of === kind);
  const sum = (of: 'post_quantum' | 'older' | 'unknown') =>
    own.reduce((all, day) => all + day[of], 0);
  return { good: sum('post_quantum'), old: sum('older'), unknown: sum('unknown') };
}

function Counts({ items }: { items: Use['items'] }) {
  const texts = useMessages().settingsPage;
  const language = useLanguage();
  const numbers = new Intl.NumberFormat(language);
  const shares = new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: 1 });
  const rows = KINDS.map((kind) => {
    const { good, old, unknown } = sumsOf(items, kind);
    const share = good + old === 0 ? '–' : shares.format(old / (good + old));
    const counts = [good, old, unknown].map((count) => numbers.format(count));
    return { id: kind, cells: [texts.browserKinds[kind], ...counts, share] };
  });
  return (
    <>
      <Table heads={texts.browserHeads} rows={rows} />
      <Note>{texts.browsersCounted}</Note>
    </>
  );
}

function Rule({ clients }: { clients: Use['clients'] }) {
  const texts = useMessages().settingsPage;
  return (
    <>
      <p>{texts.oldClients[clients]}</p>
      {clients === 'refuse' ? (
        <ActButton path="/api/v1/browsers/set" input={{ clients: 'warn' }}>
          {texts.warnClients}
        </ActButton>
      ) : (
        <OpenForm label={texts.refuseClients}>
          {(close, cancel) => (
            <ActForm
              path="/api/v1/browsers/set"
              submit={texts.refuseClients}
              read={() => ({ clients: 'refuse' })}
              onDone={close}
              more={cancel}
            >
              <p>{texts.refuseClientsWhy}</p>
            </ActForm>
          )}
        </OpenForm>
      )}
    </>
  );
}
