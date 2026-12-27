import type { Schemas } from '../../api/client.ts';
import { parted } from '../../domain/find.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { LongTextField, SelectField, TextField, useWrongIn } from '../../parts/form.tsx';
import { Input, Select, TextArea } from '../../ui/field.tsx';
import { Alert, Note } from '../../ui/page.tsx';
import { Repeated } from './repeated.tsx';
import { fieldText, type Flag } from './values.ts';

const MOST = 20;
export const PURPOSES = [
  'release',
  'kill_switch',
  'experiment',
  'access',
  'other',
] as const satisfies readonly Schemas['Purpose'][];

export const purposeOf = (typed: Typed): Schemas['Purpose'] =>
  PURPOSES.find((one) => one === typed.text('purpose')) ?? 'other';

export const tagsOf = (typed: Typed): string[] => parted(typed.text('tags'));

/** What a new flag and an old one both ask for. */
export function AboutFields({ flag }: { flag?: Flag }) {
  const texts = useMessages().flagsPage;
  return (
    <>
      <TextField name="name" label={texts.proposed.fields.name} value={flag?.name} />
      <LongTextField name="description" label={texts.description} value={flag?.description} />
      <SelectField
        name="purpose"
        label={texts.proposed.fields.purpose}
        value={flag?.purpose}
        choices={PURPOSES.map((one) => [one, texts.proposed.words.purpose[one]])}
      />
      <TextField
        name="tags"
        label={texts.tags}
        hint={texts.tagsHint}
        value={flag?.tags.join(', ')}
      />
    </>
  );
}

/** `readVariations` reads them. */
export function VariationFields({ flag, kind }: { flag?: Flag; kind: Schemas['ValueKind'] }) {
  const texts = useMessages().flagsPage;
  const there = flag?.variations ?? [];
  const wrong = [
    useWrongIn('variations'),
    useWrongIn('variations.key'),
    useWrongIn('variations.name'),
    useWrongIn('variations.value'),
  ].find((one) => one !== undefined);
  return (
    <>
      <Note>{texts.variationsMean}</Note>
      <Repeated
        first={Math.max(there.length, 2)}
        least={2}
        most={MOST}
        title={texts.oneVariation}
        add={texts.addVariation}
      >
        {(which) => <OneVariation variation={there[which]} kind={kind} />}
      </Repeated>
      {wrong !== undefined && <Alert>{texts.wrongVariations(wrong)}</Alert>}
    </>
  );
}

function OneVariation({
  variation,
  kind,
}: {
  variation: Flag['variations'][number] | undefined;
  kind: Schemas['ValueKind'];
}) {
  const texts = useMessages().flagsPage;
  const { yes, no } = useMessages().proposalsPage;
  const value = variation && fieldText(kind, variation.value);
  const facts = { name: 'variations.value', label: texts.proposed.fields.value, value };
  return (
    <>
      <Input
        name="variations.key"
        label={texts.proposed.fields.key}
        hint={texts.keyHint}
        value={variation?.key}
      />
      <Input name="variations.name" label={texts.nameForStaff} value={variation?.name} />
      {kind === 'switch' && (
        <Select
          {...facts}
          choices={[
            ['true', yes],
            ['false', no],
          ]}
        />
      )}
      {kind === 'data' && <TextArea {...facts} hint={texts.dataHint} />}
      {kind === 'text' && <TextArea {...facts} />}
      {kind === 'number' && <Input {...facts} />}
    </>
  );
}
