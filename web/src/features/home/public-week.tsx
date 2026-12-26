import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer, useOwnLanguage } from '../../parts/company.ts';
import { Shown } from '../../parts/shown.tsx';
import { type Place, StudioWeek, useWeek } from '../../parts/week-of-studio.tsx';
import type { Card } from '../../ui/week.tsx';

type Studio = Schemas['StudioInfo'];
interface Moving {
  readonly place: Place;
  readonly onGo: (place: Place) => void;
}

/** The week as everyone sees it. */
export function PublicWeek(moving: Moving) {
  return (
    <Shown reading={useRead('/api/v1/studios')}>
      {({ items }) => {
        // A studio with private sessions alone has no timetable, and no empty one is shown.
        const studios = items.filter((studio) => studio.style !== 'private');
        return studios.length === 0 ? null : <Weeks studios={studios} {...moving} />;
      }}
    </Shown>
  );
}

function Weeks({ studios, place, onGo }: Moving & { studios: readonly Studio[] }) {
  const { studio, days } = useWeek(studios, place);
  return studio === undefined ? null : (
    <OneWeek studios={studios} studio={studio} days={days} onGo={onGo} />
  );
}

function useNames(): (session: Schemas['PublicSession']) => string[] {
  const texts = useMessages().schedulePage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const { outcome } = useRead('/api/v1/instructors');
  const instructors = outcome?.type === 'ok' ? outcome.value.items : [];
  return (session) => {
    const instructor = instructors.find((one) => one.person_id === session.instructor_id);
    const name = instructor && inLanguage(instructor.copy, language, own)?.name;
    const facts = [
      session.cancelled ? texts.cancelled : null,
      name,
      session.room,
      session.online ? texts.online : null,
    ];
    return facts.filter((fact) => fact != null);
  };
}

function OneWeek({
  studios,
  studio,
  days,
  onGo,
}: {
  studios: readonly Studio[];
  studio: Studio;
  days: readonly string[];
  onGo: (place: Place) => void;
}) {
  const language = useLanguage();
  const { nameOf } = useOffer();
  const facts = useNames();
  const reading = useRead('/api/v1/schedule', {
    studio_id: studio.studio_id,
    from: days[0] ?? '',
    to: days[6] ?? '',
  });
  const card = (session: Schemas['PublicSession']): Card => ({
    id: session.session_id,
    day: session.when.day,
    title: `${timeText(session.when.time, language)} ${nameOf(session.service_id)}`,
    lines: facts(session),
    isOff: session.cancelled,
  });
  const { outcome } = reading;
  return (
    <StudioWeek
      studios={studios}
      studio={studio}
      days={days}
      cards={outcome?.type === 'ok' ? outcome.value.items.map(card) : []}
      pending={outcome?.type === 'ok' ? null : <Shown reading={reading}>{() => null}</Shown>}
      onGo={onGo}
    />
  );
}
