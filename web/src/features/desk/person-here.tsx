import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { WithFace } from '../../parts/face.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { PersonNow } from '../../parts/person-now.tsx';
import { Onward, Section } from '../../ui/page.tsx';

/** Whoever stands at the desk, and everything that is done with them there. */
export function PersonHere({ studio, person }: { studio: Studio; person: string }) {
  const texts = useMessages().deskPage;
  const { outcome } = useRead('/api/v1/desk/find', {
    studio_id: studio.studio_id,
    person_id: person,
  });
  const found = outcome?.type === 'ok' ? outcome.value.items[0]?.person : undefined;
  return (
    <Section title={found === undefined ? '…' : fullName(found)}>
      {found !== undefined && (
        <WithFace name={found} photo={found.photo} size="large">
          {found.email ?? found.phone}
        </WithFace>
      )}
      <PersonNow studio={studio} person={person} />
      <Onward>
        <Link to="/clients/$person" params={{ person }}>
          {texts.wholeRecord}
        </Link>
      </Onward>
    </Section>
  );
}
