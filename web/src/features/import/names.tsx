import type { Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import type { Choice } from '../../ui/field.tsx';
import { Note, Section } from '../../ui/page.tsx';

type Import = Schemas['ImportInfo'];
type Name = Import['names'][number];
type Kind = Name['kind'];
type Decided = Schemas['DecidedName'];

const KINDS = [
  'service',
  'staff',
  'room',
  'pass',
  'membership',
  'appointment',
] as const satisfies readonly Kind[];
/** Of a person, a room or a kind of private session, nothing can be made from its name alone. */
const MADE: readonly Kind[] = ['service', 'pass', 'membership'];
/** A class comes over without them. */
const LACKED: readonly Kind[] = ['staff', 'room'];

/** Its place in the list, because a name can have any letters. */
const fieldOf = (place: number): string => `name-${place}`;

/** As the form shows it: what was decided or, while it is open, what we suggest. */
const valueOf = ({ decision, our_id }: Name): string =>
  decision === 'create' || decision === 'leave_out' ? decision : (our_id ?? '');

function decidedAs({ kind, plain }: Name, value: string): Decided {
  if (value === '') {
    return { kind, plain, decision: 'open', our_id: null };
  }
  return value === 'create' || value === 'leave_out'
    ? { kind, plain, decision: value, our_id: null }
    : { kind, plain, decision: 'ours', our_id: value };
}

/** Only what is new, because names that have rows here already cannot change. */
const changesIn = (typed: Typed, names: readonly Name[]): Decided[] =>
  names.flatMap((name, place) => {
    const decided = decidedAs(name, typed.text(fieldOf(place)));
    const isSame =
      decided.decision === name.decision &&
      (decided.decision !== 'ours' || decided.our_id === name.our_id);
    return isSame ? [] : [decided];
  });

/** What the names of the old system stand for. */
export function Names({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const { names } = known;
  if (names.length === 0 || known.busy != null) {
    return null;
  }
  return (
    <Section title={texts.names}>
      <Note>{texts.namesWhy}</Note>
      <ActForm
        path="/api/v1/imports/names"
        submit={texts.saveNames}
        marks={{ names: names.map((_, place) => fieldOf(place)) }}
        read={(typed) => ({ import_id: known.import_id, names: changesIn(typed, names) })}
      >
        {KINDS.map((kind) => (
          <OfOneKind key={kind} kind={kind} known={known} />
        ))}
      </ActForm>
    </Section>
  );
}

function OfOneKind({ kind, known }: { kind: Kind; known: Import }) {
  const texts = useMessages().importPage;
  const names = known.names
    .map((name, place) => ({ name, place }))
    .filter(({ name }) => name.kind === kind);
  const ours = known.choices.filter((one) => one.kind === kind);
  const choices: Choice[] = [
    ['', texts.openName],
    ...(MADE.includes(kind) ? [['create', texts.makeNew] as const] : []),
    ['leave_out', LACKED.includes(kind) ? texts.leaveBlank : texts.leaveOut],
    ...ours.map(({ our_id, name }) => [our_id, name] as const),
  ];
  return (
    names.length > 0 && (
      <fieldset>
        <legend>{texts.kinds[kind]}</legend>
        {names.map(({ name, place }) => (
          <SelectField
            key={name.plain}
            name={fieldOf(place)}
            label={name.name}
            value={valueOf(name)}
            choices={choices}
          />
        ))}
      </fieldset>
    )
  );
}
