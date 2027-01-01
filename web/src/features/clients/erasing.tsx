import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { EraseForm } from '../../parts/erasing.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Section } from '../../ui/page.tsx';

/** On the page of a client: deletes their data for good. */
export function EraseClient({
  person,
  onErased,
}: {
  person: Schemas['PersonRecord'];
  onErased: () => void;
}) {
  const texts = useMessages().erasingPage;
  if (!canFor(useMe(), 'company.edit', null)) {
    return null;
  }
  const name = fullName(person.details);
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <OpenForm label={texts.title}>
        {(close, cancel) => (
          <ReadErase
            personId={person.person_id}
            name={name}
            close={close}
            cancel={cancel}
            onErased={onErased}
          />
        )}
      </OpenForm>
    </Section>
  );
}

function ReadErase({
  personId,
  name,
  close,
  cancel,
  onErased,
}: {
  personId: string;
  name: string;
  close: () => void;
  cancel: ReactNode;
  onErased: () => void;
}) {
  const texts = useMessages().erasingPage;
  return (
    <Shown reading={useRead('/api/v1/people/erasure', { person_id: personId })}>
      {({ unsettled, mentions }) => (
        <EraseForm
          path="/api/v1/people/erase"
          words={texts.staff}
          unsettledTexts={texts.unsettled}
          name={name}
          unsettled={unsettled}
          mentions={mentions}
          read={(typed_name) => ({ person_id: personId, typed_name })}
          onDone={() => {
            close();
            onErased();
          }}
          more={cancel}
        />
      )}
    </Shown>
  );
}
