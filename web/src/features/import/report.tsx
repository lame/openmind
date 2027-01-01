import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { cents } from '../../domain/cents.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';

type Import = Schemas['ImportInfo'];
type Part = Schemas['ImportPart'];
type Verdict = Schemas['Verdict'];

/** The columns of the report, and which verdicts each counts. */
const COLUMNS: readonly (readonly Verdict[])[] = [
  ['unchecked', 'create', 'link', 'update'],
  ['gone'],
  ['same'],
  ['over'],
  ['left_out'],
  ['problem'],
];
const IN_MONEY: readonly Schemas['Measure'][] = ['credit', 'gift_cards', 'next_bills'];

const partsOf = (known: Import): Part[] => [...new Set(known.counts.map(({ part }) => part))];

/** What becomes of the rows, and what both systems say. */
export function Report({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  if (known.counts.length === 0) {
    return null;
  }
  const { what, comes, gone, same, over, leftOut, problem } = texts.heads;
  const troubled = partsOf(known).filter((part) =>
    known.counts.some((one) => one.part === part && one.troubled > 0),
  );
  return (
    <Section title={texts.report}>
      <Table
        heads={[what, comes, gone, same, over, leftOut, problem]}
        rows={partsOf(known).map((part) => ({
          id: part,
          cells: [texts.parts[part], ...COLUMNS.map((verdicts) => countOf(known, part, verdicts))],
        }))}
      />
      <Row>
        {troubled.map((part) => (
          <OpenForm key={part} isShow label={texts.lookAt(texts.parts[part])}>
            {(_, close) => (
              <>
                <Rows importId={known.import_id} part={part} />
                {close}
              </>
            )}
          </OpenForm>
        ))}
      </Row>
      {known.state === 'applied' && <BothSides known={known} />}
    </Section>
  );
}

const countOf = (known: Import, part: Part, verdicts: readonly Verdict[]): number =>
  known.counts
    .filter((one) => one.part === part && verdicts.includes(one.verdict))
    .reduce((sum, { rows }) => sum + rows, 0);

function BothSides({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  const { what, theirs, ours, off } = texts.comparedHeads;
  return (
    <>
      <h3>{texts.compared}</h3>
      <Table
        heads={[what, theirs, ours, off]}
        rows={known.compared.map((one) => {
          const said = (amount: number): string =>
            IN_MONEY.includes(one.measure)
              ? moneyText(cents(amount), known.currency, language)
              : amount.toLocaleString(language);
          return {
            id: one.measure,
            cells: [
              texts.measures[one.measure],
              said(one.theirs),
              said(one.ours),
              one.ours === one.theirs ? (
                '0'
              ) : (
                <strong key="off">{said(one.ours - one.theirs)}</strong>
              ),
            ],
          };
        })}
      />
    </>
  );
}

/** The rows that someone should look at, a page at a time. */
function Rows({ importId, part }: { importId: string; part: Part }) {
  const texts = useMessages().importPage;
  const [after, setAfter] = useState<string>();
  const about = { import_id: importId, part, ...(after !== undefined && { after }) };
  return (
    <Shown reading={useRead('/api/v1/imports/rows', about)}>
      {({ items, next }) => (
        <>
          {items.length === 0 && <Note>{texts.noneToLookAt}</Note>}
          <List>
            {items.map((row) => (
              <OneRow key={row.outside_id} row={row} />
            ))}
          </List>
          {next != null && (
            <Button
              quiet
              onPress={() => {
                setAfter(next);
              }}
            >
              {texts.more}
            </Button>
          )}
        </>
      )}
    </Shown>
  );
}

/** What tells a person which row it is. */
const TELLING = [
  'full_name',
  'given_name',
  'family_name',
  'email',
  'person_id',
  'product',
  'service',
  'day',
  'gift_code',
];

function OneRow({ row }: { row: Schemas['ImportRowInfo'] }) {
  const texts = useMessages().importPage;
  const about = TELLING.flatMap((field) => row.said[field] ?? []);
  return (
    <Item>
      {about.length === 0 ? row.outside_id : about.join(' · ')}
      <Note>{texts.verdicts[row.verdict]}</Note>
      {row.troubles.map(({ kind, field }) => (
        <Note key={`${kind}-${field}`}>
          {texts.fields[field]}: {texts.troubles[kind]}
        </Note>
      ))}
    </Item>
  );
}
