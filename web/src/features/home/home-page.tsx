import { Link } from '@tanstack/react-router';
import { lazy, Suspense } from 'react';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { FavoritesRoom } from '../../parts/favorites-room.tsx';
import type { Entry } from '../../parts/known.tsx';
import { useMe } from '../../parts/me.ts';
import { NotLiveYet } from '../../parts/not-live.tsx';
import { Shown } from '../../parts/shown.tsx';
import type { Place } from '../../parts/week-of-studio.tsx';
import { Guard } from '../../ui/not-loaded.tsx';
import { Note, Onward, Page } from '../../ui/page.tsx';
import { PublicCourses } from './public-courses.tsx';
import { PublicWeek } from './public-week.tsx';

/** Who this instance belongs to. A new one points to its set-up. */
export function HomePage({
  place,
  entry,
  onGo,
}: {
  place: Place;
  entry: Entry;
  onGo: (place: Place) => void;
}) {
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
      <NotLiveYet />
      <AtWork />
      <ToPrivate />
      <PublicWeek place={place} entry={entry} onGo={onGo} />
      <PublicCourses />
    </Page>
  ) : (
    <Page>
      <Shown reading={instance}>{() => null}</Shown>
    </Page>
  );
}

/** Clients never load it. */
const Favorites = lazy(async () => ({
  default: (await import('../../parts/favorites.tsx')).Favorites,
}));

/** What someone who works here uses most. Without it, the page goes on as it is. */
function AtWork() {
  const isAtWork = (useMe()?.permissions.length ?? 0) > 0;
  return isAtWork ? (
    <Guard instead={() => null}>
      <Suspense fallback={<FavoritesRoom />}>
        <Favorites />
      </Suspense>
    </Guard>
  ) : null;
}

/** Only where there is something private to book, in a studio that is open. */
function ToPrivate() {
  const texts = useMessages().bookingPage;
  const readings = [useRead('/api/v1/appointments/options'), useRead('/api/v1/studios')];
  const hasSome = readings.every(
    ({ outcome }) => outcome?.type === 'ok' && outcome.value.items.length > 0,
  );
  return hasSome ? (
    <Onward>
      <Link to="/book">{texts.bookPrivate}</Link>
    </Onward>
  ) : null;
}
