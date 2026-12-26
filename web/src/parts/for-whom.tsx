import { type ReactNode, useState } from 'react';
import { useReadIf } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import type { Me } from './me.ts';
import { Select } from '../ui/field.tsx';

/** Asks whom it is for, if the reader looks after someone. */
export function ForWhom({ me, children }: { me: Me; children: (person: string) => ReactNode }) {
  return <ForAnyone me={me}>{(person) => children(person ?? me.person_id)}</ForAnyone>;
}

/** The same, also for a visitor, who is nobody yet. What is open stays open while they sign in. */
export function ForAnyone({
  me,
  children,
}: {
  me: Me | null;
  children: (person: string | null) => ReactNode;
}) {
  const [picked, setPicked] = useState<string>();
  const { outcome } = useReadIf(me !== null, '/api/v1/me/family');
  const family = outcome?.type === 'ok' ? outcome.value.items : [];
  const others = family.filter(({ can_book }) => can_book);
  const own = me?.person_id ?? null;
  return (
    <>
      {me !== null && others.length > 0 && (
        <Whom me={me} others={others} person={picked ?? me.person_id} onPick={setPicked} />
      )}
      {children(own === null ? null : (picked ?? own))}
    </>
  );
}

function Whom({
  me,
  others,
  person,
  onPick,
}: {
  me: Me;
  others: readonly Pick<Me, 'person_id' | 'given_name' | 'family_name'>[];
  person: string;
  onPick: (person: string) => void;
}) {
  const texts = useMessages().bookingPage;
  return (
    <Select
      name="person_id"
      label={texts.forWhom}
      value={person}
      choices={[
        [me.person_id, texts.forMe(fullName(me))],
        ...others.map((one) => [one.person_id, fullName(one)] as const),
      ]}
      onPick={onPick}
    />
  );
}
