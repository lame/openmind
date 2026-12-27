import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { useWrongIn } from '../../parts/form.tsx';
import { Input, Select, TextArea } from '../../ui/field.tsx';
import { Alert, Note } from '../../ui/page.tsx';
import { Repeated } from './repeated.tsx';
import { type Clause, TESTS, valuesText } from './values.ts';

const MOST = 20;
/** A question that nobody has filled in yet. */
export const NEW_CLAUSE: Clause = {
  kind: 'visitor',
  attribute: '',
  is: 'one_of',
  values: [],
  not: false,
};
/** What we know of someone who signed in, and what a page often says. */
const OFTEN = ['level', 'tags', 'has_pass', 'is_staff', 'country', 'language', 'key'];

/** Questions about the visitor that must all be true. `readClauses` reads them. */
export function ClauseFields({ clauses }: { clauses: readonly Clause[] }) {
  const texts = useMessages().flagsPage;
  const isWrong = useWrongIn('rules.all') !== undefined;
  return (
    <>
      <Note>{texts.clausesMean}</Note>
      <Repeated
        first={clauses.length}
        least={0}
        most={MOST}
        title={texts.question}
        add={texts.addQuestion}
      >
        {(which) => <Fields clause={clauses[which]} />}
      </Repeated>
      {isWrong && <Alert>{texts.wrongClauses}</Alert>}
    </>
  );
}

function Fields({ clause }: { clause: Clause | undefined }) {
  const texts = useMessages().flagsPage;
  const { kind, attribute, is: before, not } = clause ?? NEW_CLAUSE;
  const [is, setIs] = useState<string>(before);
  return (
    <>
      <Input name="all.kind" label={texts.kind} value={kind} suggestions={['visitor', 'person']} />
      <Select
        name="all.is"
        label={texts.proposed.fields.is}
        value={is}
        choices={TESTS.map((one) => [one, texts.proposed.words.is[one]])}
        onPick={setIs}
      />
      {is === 'in_segment' ? (
        <SegmentFields clause={clause} />
      ) : (
        <>
          <Input
            name="all.attribute"
            label={texts.attribute}
            hint={texts.attributeHint}
            value={attribute}
            suggestions={OFTEN}
          />
          <TextArea
            name="all.values"
            label={texts.values}
            hint={texts.valuesHint}
            value={linesOf(clause)}
          />
        </>
      )}
      <Select
        name="all.not"
        label={texts.answer}
        value={not ? 'yes' : 'no'}
        choices={[
          ['no', texts.answerTrue],
          ['yes', texts.answerNot],
        ]}
      />
    </>
  );
}

const linesOf = (clause: Clause | undefined): string | undefined =>
  clause && valuesText(clause).join('\n');

function SegmentFields({ clause }: { clause: Clause | undefined }) {
  const texts = useMessages().flagsPage;
  const { outcome } = useRead('/api/v1/flags/segments');
  const segments = outcome?.type === 'ok' ? outcome.value.items.map(({ key }) => key) : [];
  return (
    <>
      {/* Every question has every field, or the lists would not belong together. */}
      <input type="hidden" name="all.attribute" value="" />
      <TextArea
        name="all.values"
        label={texts.segmentKeys}
        hint={segments.join(', ') || undefined}
        value={linesOf(clause)}
      />
    </>
  );
}
