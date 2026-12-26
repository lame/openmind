import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { PersonPicker } from '../../parts/person-picker.tsx';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Other = Schemas['Guardianship'];
type Side = 'guardian' | 'dependent';

/** Who is the guardian and who the dependent, when the other one is on this side. */
const pair = (personId: string, otherId: string, side: Side) =>
  side === 'guardian'
    ? { guardian_id: otherId, dependent_id: personId }
    : { guardian_id: personId, dependent_id: otherId };

export function Family({ person, canEdit }: { person: Schemas['PersonRecord']; canEdit: boolean }) {
  const texts = useMessages().clientsPage;
  const { person_id, guardians, dependents } = person;
  const line = (side: Side) => (other: Other) => (
    <Relative
      key={`${side} ${other.person_id}`}
      personId={person_id}
      other={other}
      side={side}
      canEdit={canEdit}
    />
  );
  return (
    <Section title={texts.household}>
      <List>
        {guardians.map(line('guardian'))}
        {dependents.map(line('dependent'))}
      </List>
      {canEdit && (
        <Row>
          <AddRelative personId={person_id} side="dependent" label={texts.addDependent} />
          <AddRelative personId={person_id} side="guardian" label={texts.addGuardian} />
        </Row>
      )}
    </Section>
  );
}

function Relative({
  personId,
  other,
  side,
  canEdit,
}: {
  personId: string;
  other: Other;
  side: Side;
  canEdit: boolean;
}) {
  const messages = useMessages();
  const texts = messages.clientsPage;
  const name = fullName(other);
  const facts = [other.can_book ? texts.canBook : '', other.can_pay ? texts.canPay : ''].filter(
    Boolean,
  );
  const actions = canEdit && (
    <>
      <OpenForm label={messages.settingsPage.change} title={name}>
        {(close, cancel) => (
          <GuardianForm
            pair={pair(personId, other.person_id, side)}
            now={other}
            onDone={close}
            cancel={cancel}
          />
        )}
      </OpenForm>
      <ActButton
        path="/api/v1/people/guardians/remove"
        input={pair(personId, other.person_id, side)}
      >
        {messages.remove}
      </ActButton>
    </>
  );
  return (
    <Item actions={actions}>
      <Link to="/clients/$person" params={{ person: other.person_id }}>
        {side === 'guardian' ? texts.lookedAfterBy(name) : texts.guardianOf(name)}
      </Link>
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}

function GuardianForm({
  pair: both,
  now,
  onDone,
  cancel,
}: {
  pair: ReturnType<typeof pair>;
  now: Pick<Other, 'can_book' | 'can_pay'>;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().clientsPage;
  return (
    <ActForm
      path="/api/v1/people/guardians/set"
      read={(typed) => ({
        ...both,
        can_book: typed.isOn('can_book'),
        can_pay: typed.isOn('can_pay'),
      })}
      onDone={onDone}
      more={cancel}
    >
      <Tick name="can_book" label={texts.canBook} on={now.can_book} />
      <Tick name="can_pay" label={texts.canPay} on={now.can_pay} />
    </ActForm>
  );
}

function AddRelative({ personId, side, label }: { personId: string; side: Side; label: string }) {
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <PickRelative personId={personId} side={side} onDone={close} cancel={cancel} />
      )}
    </OpenForm>
  );
}

function PickRelative({
  personId,
  side,
  onDone,
  cancel,
}: {
  personId: string;
  side: Side;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().settingsPage;
  const [other, setOther] = useState<Schemas['PersonLine']>();
  return other === undefined ? (
    <>
      <PersonPicker label={texts.findPerson} onPick={setOther} />
      {cancel}
    </>
  ) : (
    <>
      <p>{fullName(other)}</p>
      <GuardianForm
        pair={pair(personId, other.person_id, side)}
        now={{ can_book: true, can_pay: true }}
        onDone={onDone}
        cancel={cancel}
      />
    </>
  );
}
