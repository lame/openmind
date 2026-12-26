import { type ReactNode, useState } from 'react';
import { useRead } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import type { Me } from './me.ts';
import { Select } from '../ui/field.tsx';

/** Asks whom it is for, if the reader looks after someone. */
export function ForWhom({ me, children }: { me: Me; children: (person: string) => ReactNode }) {
  const texts = useMessages().bookingPage;
  const [person, setPerson] = useState(me.person_id);
  const { outcome } = useRead('/api/v1/me/family');
  const family = outcome?.type === 'ok' ? outcome.value.items : [];
  const others = family.filter(({ can_book }) => can_book);
  return (
    <>
      {others.length > 0 && (
        <Select
          name="person_id"
          label={texts.forWhom}
          value={person}
          choices={[
            [me.person_id, texts.forMe(fullName(me))],
            ...others.map((one) => [one.person_id, fullName(one)] as const),
          ]}
          onPick={setPerson}
        />
      )}
      {children(person)}
    </>
  );
}
