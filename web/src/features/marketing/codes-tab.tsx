import { Link } from '@tanstack/react-router';
import { useMessages } from '../../i18n/context.ts';
import { canFor, useMe } from '../../parts/me.ts';
import { Note, Onward, Section } from '../../ui/page.tsx';
import { CodeRows } from './codes.tsx';

/** What the discount codes brought in. */
export function CodesTab() {
  const texts = useMessages().codesPage;
  const makes = canFor(useMe(), 'offer.edit', null);
  return (
    <Section title={texts.title}>
      <Note>{texts.mean}</Note>
      <CodeRows empty={texts.none} withPlan />
      {makes ? (
        <Onward>
          <Link to="/settings/products">{texts.make}</Link>
        </Onward>
      ) : (
        <Note>{texts.whoMakes}</Note>
      )}
    </Section>
  );
}
