import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import type { Choice } from '../../ui/field.tsx';

type ImportFile = Schemas['ImportFileInfo'];
type Template = Schemas['ImportTemplate'];
type Layout = Schemas['Layout'];
type Columns = Layout['columns'];
type Part = Schemas['ImportPart'];

const LONGEST_EXAMPLE = 24;

/** The first cell of a column that says something. */
const exampleOf = (file: ImportFile, column: number): string => {
  const cells = file.sample.map((row) => row[column]?.trim() ?? '');
  return (cells.find((cell) => cell !== '') ?? '').slice(0, LONGEST_EXAMPLE);
};

const columnsOf = (typed: Typed, { fields }: Template): Columns => {
  const chosen = fields.flatMap(({ field }) => {
    const column = typed.text(field);
    return column === '' ? [] : [[field, Number(column)] as const];
  });
  return Object.fromEntries(chosen);
};

const readLayout = (typed: Typed, template: Template): Layout => ({
  part: template.part,
  columns: columnsOf(typed, template),
  writing: {
    days: typed.text('days') === 'day_first' ? 'day_first' : 'month_first',
    decimals: typed.text('decimals') === 'comma' ? 'comma' : 'point',
    country_code: typed.maybe('country_code'),
  },
});

/** The columns that were chosen or, for another part, those that would fit. */
const columnsFor = ({ fits }: ImportFile, known: Layout | undefined, part: Part): Columns =>
  known?.part === part ? known.columns : (fits[part] ?? {});

/** What a file is about and which column holds what. What it seems to be is chosen already. */
export function LayoutForm({
  file,
  templates,
  onDone,
  cancel,
}: {
  file: ImportFile;
  templates: readonly Template[];
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().importPage;
  const known = file.layout ?? file.likely ?? undefined;
  const [part, setPart] = useState(known?.part);
  const template = templates.find((one) => one.part === part);
  return (
    <ActForm
      path="/api/v1/imports/files/set"
      needs={() => (template === undefined ? ['part'] : [])}
      marks={{ layout: ['part'] }}
      read={(typed) => ({
        file_id: file.file_id,
        layout: template === undefined ? null : readLayout(typed, template),
      })}
      onDone={onDone}
      more={cancel}
    >
      <SelectField
        name="part"
        label={texts.about}
        value={part}
        choices={[
          ...(known === undefined ? [['', texts.choose] as const] : []),
          ...templates.map((one) => [one.part, texts.parts[one.part]] as const),
        ]}
        onPick={(picked) => {
          setPart(templates.find((one) => one.part === picked)?.part);
        }}
      />
      {template !== undefined && (
        <>
          <ColumnFields
            key={part}
            file={file}
            template={template}
            columns={columnsFor(file, known, template.part)}
          />
          <WritingFields writing={known?.writing} hasPhones={part === 'people'} />
        </>
      )}
    </ActForm>
  );
}

function ColumnFields({
  file,
  template,
  columns,
}: {
  file: ImportFile;
  template: Template;
  columns: Columns;
}) {
  const texts = useMessages().importPage;
  const hints = { needed: texts.needed, one_of: texts.oneOf, optional: undefined };
  const choices: Choice[] = file.headers.map((header, column) => [
    String(column),
    texts.column(header, exampleOf(file, column)),
  ]);
  return template.fields.map(({ field, wanted }) => (
    <SelectField
      key={field}
      name={field}
      label={texts.fields[field]}
      hint={hints[wanted]}
      value={String(columns[field] ?? '')}
      choices={[['', texts.noColumn], ...choices]}
    />
  ));
}

function WritingFields({
  writing,
  hasPhones,
}: {
  writing: Layout['writing'] | undefined;
  hasPhones: boolean;
}) {
  const texts = useMessages().importPage;
  const { dayOrders, decimalSigns } = texts;
  return (
    <>
      <SelectField
        name="days"
        label={texts.days}
        value={writing?.days}
        choices={[
          ['month_first', dayOrders.month_first],
          ['day_first', dayOrders.day_first],
        ]}
      />
      <SelectField
        name="decimals"
        label={texts.decimals}
        value={writing?.decimals}
        choices={[
          ['point', decimalSigns.point],
          ['comma', decimalSigns.comma],
        ]}
      />
      {hasPhones && (
        <TextField
          name="country_code"
          inputMode="numeric"
          label={texts.countryCode}
          hint={texts.countryCodeHint}
          value={writing?.country_code ?? undefined}
        />
      )}
    </>
  );
}
