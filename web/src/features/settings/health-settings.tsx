import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { sizeText } from '../../domain/size.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Facts, Item, List, Note, Section } from '../../ui/page.tsx';

type Health = Schemas['Health'];

export function HealthSettings() {
  const texts = useMessages().healthPage;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Shown reading={useRead('/api/v1/upkeep/health')}>
        {(health) => <Found health={health} />}
      </Shown>
    </Section>
  );
}

function Found({ health }: { health: Health }) {
  const texts = useMessages().healthPage;
  const language = useLanguage();
  const { backup_at, ledger_at, database_bytes, database_percent, work } = health;
  const { sending_waits, sending_late_minutes, sending_failed } = health;
  return (
    <>
      {health.troubles.length === 0 && <Note>{texts.allWell}</Note>}
      {health.troubles.map((trouble) => (
        <Alert key={trouble}>{texts.troubles[trouble]}</Alert>
      ))}
      <Facts
        facts={[
          [
            texts.facts.backup,
            backup_at == null ? texts.noBackup : momentText(backup_at, language),
          ],
          ...(ledger_at == null
            ? []
            : [[texts.facts.ledger, momentText(ledger_at, language)] as const]),
          [texts.facts.waits, texts.waiting(sending_waits, sending_late_minutes)],
          [texts.facts.failed, String(sending_failed)],
          [texts.facts.database, texts.full(sizeText(database_bytes, language), database_percent)],
        ]}
      />
      {work.length > 0 && <Unwell work={work} />}
    </>
  );
}

function Unwell({ work }: Pick<Health, 'work'>) {
  const texts = useMessages().healthPage;
  return (
    <>
      <h2>{texts.workTitle}</h2>
      <List>
        {work.map(({ name, late_minutes, faults_in_a_row }) => (
          <Item key={name}>
            <code translate="no">{name}</code>
            {late_minutes > 0 && <Note>{texts.late(late_minutes)}</Note>}
            {faults_in_a_row > 0 && <Note>{texts.failedTimes(faults_in_a_row)}</Note>}
          </Item>
        ))}
      </List>
    </>
  );
}
