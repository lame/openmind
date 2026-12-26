import { Link } from '@tanstack/react-router';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import type { Place } from '../../parts/week-of-studio.tsx';
import { Note, Page } from '../../ui/page.tsx';
import { PublicWeek } from './public-week.tsx';

/** Who this instance belongs to. A new one points to its set-up. */
export function HomePage({ place, onGo }: { place: Place; onGo: (place: Place) => void }) {
  const messages = useMessages();
  const instance = useRead('/api/instance');
  const { outcome } = instance;
  if (outcome?.type === 'problem' && outcome.problem.code === 'not_set_up') {
    return (
      <Page title={messages.setUpPage.title}>
        <Note>{messages.problems.not_set_up}</Note>
        <Link to="/set-up">{messages.setUpPage.toSetUp}</Link>
      </Page>
    );
  }
  return outcome?.type === 'ok' ? (
    <Page title={outcome.value.name}>
      <PublicWeek place={place} onGo={onGo} />
    </Page>
  ) : (
    <Page>
      <Shown reading={instance}>{() => null}</Shown>
    </Page>
  );
}
