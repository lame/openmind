import { Link } from '@tanstack/react-router';
import { lazy, Suspense, useEffect, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead, useReadIf } from '../../api/hooks.ts';
import { timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useOffer } from '../../parts/company.ts';
import { useInstructors } from '../../parts/instructors.ts';
import type { Entry } from '../../parts/known.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { type Place, StudioWeek, useWeek } from '../../parts/week-of-studio.tsx';
import { Note } from '../../ui/page.tsx';
import type { Card } from '../../ui/week.tsx';

const loadDialog = () => import('../../parts/book-dialog.tsx');
const BookDialog = lazy(async () => ({ default: (await loadDialog()).BookDialog }));

type Studio = Schemas['StudioInfo'];
type Session = Schemas['PublicSession'];
interface Moving {
  readonly place: Place;
  readonly entry: Entry;
  readonly onGo: (place: Place) => void;
}

/** A studio with private sessions alone has no timetable, and no empty one is shown. */
export const withTimetable = (studios: readonly Studio[]): readonly Studio[] =>
  studios.filter((studio) => studio.style !== 'private');

export const weekToRead = (studio: Studio, days: readonly string[]) => ({
  studio_id: studio.studio_id,
  from: days[0] ?? '',
  to: days[6] ?? '',
});

/** The week as everyone sees it. */
export function PublicWeek(moving: Moving) {
  return (
    <Shown reading={useRead('/api/v1/studios')}>
      {({ items }) => {
        const studios = withTimetable(items);
        if (items.length === 0) {
          return <NothingShown />;
        }
        return studios.length === 0 ? null : <Weeks studios={studios} {...moving} />;
      }}
    </Shown>
  );
}

/** No studio is open to everyone yet, and whoever can change that is told where. */
function NothingShown() {
  const texts = useMessages().settingsPage;
  const canShow = canFor(useMe(), 'company.edit', null);
  return (
    <Note>
      {texts.nothingShown} {canShow && <Link to="/settings/studios">{texts.toStudios}</Link>}
    </Note>
  );
}

function Weeks({ studios, place, entry, onGo }: Moving & { studios: readonly Studio[] }) {
  const { studio, days } = useWeek(studios, place);
  return studio === undefined ? null : (
    <OneWeek studios={studios} studio={studio} days={days} entry={entry} onGo={onGo} />
  );
}

/** With whom, where, and whether there is a place. */
function useFacts(): (session: Session) => string[] {
  const messages = useMessages();
  const nameOf = useInstructors();
  return (session) => {
    const { schedulePage, bookingPage } = messages;
    const facts = [
      session.cancelled ? schedulePage.cancelled : null,
      nameOf(session.instructor_id),
      session.room,
      session.online ? schedulePage.online : null,
      session.course_run_id == null ? null : bookingPage.inCourse,
      session.cancelled ? null : placesText(session, bookingPage),
    ];
    return facts.filter((fact) => fact != null);
  };
}

/** From so few on, people hurry. */
const FEW = 5;

function placesText(session: Session, texts: Messages['bookingPage']): string | null {
  const left = session.places_left + session.online_places_left;
  if (left === 0) {
    return texts.full;
  }
  return left <= FEW ? texts.placesLeft(left) : null;
}

/** What the reader has booked, by the class. What they cancelled late they may book again. */
function useBooked(): (session: Session) => string | undefined {
  const texts = useMessages().bookingPage;
  const me = useMe();
  const person_id = me?.person_id ?? null;
  const { outcome } = useReadIf(person_id !== null, '/api/v1/me/bookings', {
    person_id,
  });
  const coming = outcome?.type === 'ok' ? outcome.value.coming : [];
  return ({ session_id }) => {
    const visit = coming.find(
      (one) => one.session_id === session_id && one.state !== 'late_cancelled',
    );
    return visit && texts.states[visit.state];
  };
}

function OneWeek({
  studios,
  studio,
  days,
  entry,
  onGo,
}: {
  studios: readonly Studio[];
  studio: Studio;
  days: readonly string[];
  entry: Entry;
  onGo: (place: Place) => void;
}) {
  const language = useLanguage();
  const { nameOf } = useOffer();
  const facts = useFacts();
  const booked = useBooked();
  const [opened, setOpened] = useState<string>();
  const reading = useRead('/api/v1/schedule', weekToRead(studio, days));
  const { outcome } = reading;
  const sessions = outcome?.type === 'ok' ? outcome.value.items : [];
  const session = sessions.find(({ session_id }) => session_id === opened);
  const card = (one: Session): Card => ({
    id: one.session_id,
    day: one.when.day,
    title: `${timeText(one.when.time, language)} ${nameOf(one.service_id)}`,
    lines: [...facts(one), booked(one)].filter((line) => line !== undefined),
    isOff: one.cancelled,
    ...(!one.cancelled && {
      onOpen: () => {
        setOpened(one.session_id);
      },
    }),
  });
  const isThere = outcome?.type === 'ok';
  useEffect(() => {
    if (isThere) {
      // The week comes first. Then the dialog, so that it is there at the first press.
      void loadDialog().catch(() => undefined);
    }
  }, [isThere]);
  return (
    <>
      <StudioWeek
        studios={studios}
        studio={studio}
        days={days}
        cards={sessions.map(card)}
        pending={isThere ? null : <Shown reading={reading}>{() => null}</Shown>}
        onGo={onGo}
      />
      {session !== undefined && (
        <Suspense fallback={null}>
          <BookDialog
            studioId={studio.studio_id}
            session={session}
            timeZone={studio.time_zone}
            facts={facts(session)}
            entry={entry}
            onClose={() => {
              setOpened(undefined);
            }}
          />
        </Suspense>
      )}
    </>
  );
}
