import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Button, Facts, Item, List, Note, Section } from '../../ui/page.tsx';

type Backup = Schemas['BackupInfo'];

export function BackupSettings() {
  const texts = useMessages().backupsPage;
  const [isAsked, setIsAsked] = useState(false);
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Shown reading={useRead('/api/v1/upkeep/backups')}>
        {({ items, is_failing }) => (
          <>
            {is_failing && <Alert>{texts.failing}</Alert>}
            {items.length === 0 ? (
              <Note>{texts.none}</Note>
            ) : (
              <List>
                {items.map((backup) => (
                  <OneBackup key={backup.backup_id} backup={backup} />
                ))}
              </List>
            )}
          </>
        )}
      </Shown>
      <ActButton
        path="/api/v1/upkeep/backups/make"
        input={{}}
        onDone={() => {
          setIsAsked(true);
        }}
      >
        {texts.make}
      </ActButton>
      {isAsked && <Note>{texts.asked}</Note>}
    </Section>
  );
}

function OneBackup({ backup }: { backup: Backup }) {
  const texts = useMessages().backupsPage;
  const language = useLanguage();
  const { backup_id, state, made_at, size_bytes, trial, tried_at } = backup;
  return (
    <Item
      actions={
        state === 'checked' && (
          <>
            <OpenForm label={texts.lookInside}>
              {(close) => <Inside backupId={backup_id} close={close} />}
            </OpenForm>
            {trial !== 'asked' && (
              <ActButton path="/api/v1/upkeep/backups/try" input={{ backup_id }}>
                {texts.tryIt}
              </ActButton>
            )}
          </>
        )
      }
    >
      {momentText(made_at, language)}
      <Note>
        {texts.states[state]}
        {state === 'checked' && ` · ${sizeText(size_bytes, language)}`}
      </Note>
      {trial === 'asked' && <Note>{texts.trials.asked}</Note>}
      {trial != null && trial !== 'asked' && tried_at != null && (
        <Note>{texts.trials[trial](momentText(tried_at, language))}</Note>
      )}
    </Item>
  );
}

const sizeText = (bytes: number, language: string): string =>
  new Intl.NumberFormat(language, {
    style: 'unit',
    unit: 'megabyte',
    maximumFractionDigits: bytes < 1e6 ? 3 : 0,
  }).format(bytes / 1e6);

/** What a person counts, not every table. */
function Inside({ backupId, close }: { backupId: string; close: () => void }) {
  const messages = useMessages();
  const texts = messages.backupsPage;
  const names: Readonly<Record<string, string>> = texts.tables;
  return (
    <>
      <Shown reading={useRead('/api/v1/upkeep/backups/compare', { backup_id: backupId })}>
        {({ tables }) => (
          <Facts
            facts={tables.flatMap(({ table, rows_then, rows_now }) => {
              const name = names[table];
              return name === undefined ? [] : [[name, texts.thenAndNow(rows_then, rows_now)]];
            })}
          />
        )}
      </Shown>
      <Button onPress={close}>{messages.done}</Button>
    </>
  );
}
