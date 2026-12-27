import { useState } from 'react';
import type { Outcome, Schemas } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useRead } from '../../api/hooks.ts';
import { type Page, type Piece, useReadAll } from '../../api/read-all.ts';
import { csvOf } from '../../domain/csv.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';

type Part = Schemas['ImportPart'];

/** In the order in which another Openmind takes them in. */
const PARTS = [
  'people',
  'credit',
  'gift_cards',
  'passes',
  'memberships',
  'sessions',
  'bookings',
  'appointments',
  'past_visits',
  'past_sales',
] as const satisfies readonly Part[];

/** So that no file is too large for this device, or for the import that reads it again. */
const ROWS_IN_FILE = 50_000;

/** Everything the studio keeps here, as files to take along. */
export function ExportSettings() {
  const texts = useMessages().exportPage;
  const [exportId, setExportId] = useState<string | null>(null);
  return (
    <>
      <Section title={texts.title}>
        <Note>{texts.why}</Note>
        {exportId === null ? (
          <ActButton
            path="/api/v1/exports/start"
            input={{}}
            onDone={({ export_id }) => {
              setExportId(export_id);
            }}
          >
            {texts.start}
          </ActButton>
        ) : (
          <Lists exportId={exportId} />
        )}
      </Section>
      {exportId !== null && (
        <>
          <Section title={texts.everything}>
            <Note>{texts.everythingWhy}</Note>
            <Tables exportId={exportId} />
          </Section>
          <Section title={texts.media}>
            <Media />
          </Section>
        </>
      )}
      <Section title={texts.before}>
        <Before />
      </Section>
    </>
  );
}

function Lists({ exportId }: { exportId: string }) {
  const texts = useMessages().exportPage;
  return (
    <Shown reading={useRead('/api/v1/company')}>
      {({ merchants }) => (
        <>
          <Note>{texts.listsWhy}</Note>
          {merchants.map(({ merchant_id, name }) => (
            <OfOne
              key={merchant_id}
              exportId={exportId}
              merchantId={merchant_id}
              name={merchants.length > 1 ? name : null}
            />
          ))}
        </>
      )}
    </Shown>
  );
}

interface Whose {
  readonly exportId: string;
  readonly merchantId: string;
  /** Only where there are several. */
  readonly name: string | null;
}

function OfOne({ name, ...whose }: Whose) {
  return (
    <>
      {name !== null && <h3>{name}</h3>}
      <List>
        {PARTS.map((part) => (
          <OneList key={part} part={part} name={name} {...whose} />
        ))}
      </List>
    </>
  );
}

const fileName = (words: readonly (string | null)[], piece: number, kind: string): string =>
  `${words
    .concat(piece === 1 ? [] : [String(piece)])
    .filter((word) => word !== null)
    .join('-')}.${kind}`;

function OneList({ part, exportId, merchantId, name }: Whose & { part: Part }) {
  const api = useApi();
  const { saveText } = usePlatform();
  const parts = useMessages().importPage.parts;
  const about = { export_id: exportId, merchant_id: merchantId, part };
  const read = (after: string | null): Promise<Outcome<Page<readonly string[]>>> =>
    api.read('/api/v1/exports/rows', { ...about, after });
  return (
    <Saved
      label={parts[part]}
      read={read}
      save={({ rows, headers, count }) => {
        saveText(csvOf([headers, ...rows]), fileName([name, part], count, 'csv'));
      }}
    />
  );
}

function Tables({ exportId }: { exportId: string }) {
  const api = useApi();
  const { saveText } = usePlatform();
  const texts = useMessages().exportPage;
  const read = async (
    with_sensitive: boolean,
    after: string | null,
  ): Promise<Outcome<Page<string>>> => {
    const outcome = await api.read('/api/v1/exports/tables', {
      export_id: exportId,
      with_sensitive,
      after,
    });
    return outcome.type === 'ok'
      ? { type: 'ok', value: { rows: outcome.value.lines, next: outcome.value.next ?? null } }
      : outcome;
  };
  return (
    <List>
      {[false, true].map((isWhole) => (
        <Saved
          key={String(isWhole)}
          label={isWhole ? texts.withSensitive : texts.allTables}
          read={(after) => read(isWhole, after)}
          save={({ rows, count }) => {
            const words = ['openmind', 'tables', isWhole ? 'sensitive' : null];
            saveText(`${rows.join('\n')}\n`, fileName(words, count, 'jsonl'));
          }}
        />
      ))}
    </List>
  );
}

/** Something long that is read from the server and saved as one file, or as several. */
function Saved<Row>({
  label,
  read,
  save,
}: {
  label: string;
  read: (after: string | null) => Promise<Outcome<Page<Row>>>;
  save: (piece: Piece<Row>) => void;
}) {
  const texts = useMessages().exportPage;
  const reading = useReadAll();
  const [saved, setSaved] = useState(0);
  return (
    <Item
      actions={
        <Button
          quiet
          busy={reading.read !== null}
          said={texts.saveIt(label)}
          onPress={() => {
            setSaved(0);
            void reading.readAll(read, ROWS_IN_FILE, (piece) => {
              save(piece);
              setSaved(piece.count);
            });
          }}
        >
          {texts.save}
        </Button>
      }
    >
      {label}
      {reading.read !== null && <Note>{texts.read(reading.read)}</Note>}
      {reading.read === null && saved > 0 && reading.failure === undefined && (
        <Note>{texts.saved(saved)}</Note>
      )}
      <Failed failure={reading.failure} />
    </Item>
  );
}

function Media() {
  const texts = useMessages().exportPage;
  return (
    <Shown reading={useRead('/api/v1/marketing/media')}>
      {({ items }) =>
        items.length === 0 ? (
          <Note>{texts.noMedia}</Note>
        ) : (
          <List>
            {items.map(({ media_id, title, address }) => (
              <Item key={media_id}>
                <a href={address} download={title}>
                  {title}
                </a>
              </Item>
            ))}
          </List>
        )
      }
    </Shown>
  );
}

/** Every owner sees who took everything along, and when. */
function Before() {
  const texts = useMessages().exportPage;
  const language = useLanguage();
  return (
    <Shown reading={useRead('/api/v1/exports')}>
      {({ items }) =>
        items.length === 0 ? (
          <Note>{texts.never}</Note>
        ) : (
          <List>
            {items.map(({ export_id, by_name, at }) => (
              <Item key={export_id}>{texts.by(by_name, momentText(at, language))}</Item>
            ))}
          </List>
        )
      }
    </Shown>
  );
}
