import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { later, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useAsked } from '../../parts/asked.ts';
import { useOffer } from '../../parts/company.ts';
import { can, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { type Place, StudioWeek, useWeek } from '../../parts/week-of-studio.tsx';
import { Button, Page } from '../../ui/page.tsx';
import type { Card } from '../../ui/week.tsx';
import { NewDialog } from './new-dialog.tsx';
import { useIsOwn } from './own.ts';
import { SessionDialog } from './session-dialog.tsx';

type Session = Schemas['OfficeSession'];

/** The week as its staff plan it. */
export function CalendarPage({ place, onGo }: { place: Place; onGo: (place: Place) => void }) {
  const messages = useMessages();
  return (
    <Page title={messages.schedulePage.title} wide>
      <Shown reading={useRead('/api/v1/places')}>
        {({ items }) => (
          <Weeks
            studios={items.filter(({ state }) => state !== 'closed').map(toStudio)}
            place={place}
            onGo={onGo}
          />
        )}
      </Shown>
    </Page>
  );
}

const toStudio = ({ studio, rooms }: Schemas['StudioPlaces']): Studio => ({ ...studio, rooms });

function Weeks({
  studios,
  place,
  onGo,
}: {
  studios: readonly Studio[];
  place: Place;
  onGo: (place: Place) => void;
}) {
  const me = useMe();
  // Someone who works in one studio is not shown the calendar of another.
  const own = studios.filter(({ studio_id }) => can(me, 'schedule.view', studio_id));
  // Without a choice, one that they also plan.
  const planned = studios.find(({ studio_id }) => can(me, 'schedule.edit', studio_id));
  const { studio, today, days } = useWeek(own, {
    ...place,
    studio: place.studio ?? planned?.studio_id,
  });
  return studio === undefined ? null : (
    <OfficeWeek
      studios={own}
      studio={studio}
      today={today}
      days={days}
      canEdit={can(me, 'schedule.edit', studio.studio_id)}
      onGo={onGo}
    />
  );
}

interface Week {
  readonly studio: Studio;
  readonly today: string;
  readonly days: readonly string[];
  readonly canEdit: boolean;
}

const useOffice = ({ studio_id }: Studio, days: readonly string[]) =>
  useRead('/api/v1/schedule/office', { studio_id, from: days[0] ?? '', to: days.at(-1) ?? '' });

/** This week goes on until a week from today, for the list on a phone. */
const withWeekFrom = (today: string, days: readonly string[]): readonly string[] =>
  days.includes(today)
    ? [...new Set([...days, ...[1, 2, 3, 4, 5, 6].map((more) => later(today, more))])]
    : days;

function OfficeWeek({
  studios,
  onGo,
  ...week
}: Week & { studios: readonly Studio[]; onGo: (place: Place) => void }) {
  const { studio, today, canEdit } = week;
  const days = withWeekFrom(today, week.days);
  const toCard = useCard(studio);
  const [opened, setOpened] = useState<string>();
  const reading = useOffice(studio, days);
  const { outcome } = reading;
  const sessions = outcome?.type === 'ok' ? outcome.value.items : undefined;
  const session = sessions?.find(({ session_id }) => session_id === opened);
  const cards = sessions?.map((one) => ({
    ...toCard(one),
    onOpen: () => {
      setOpened(one.session_id);
    },
  }));
  return (
    <>
      <StudioWeek
        isOffice
        studios={studios}
        studio={studio}
        today={today}
        days={days}
        cards={cards ?? []}
        pending={cards ? null : <Shown reading={reading}>{() => null}</Shown>}
        onGo={onGo}
        actions={canEdit && <PlanNew {...week} />}
      />
      {session !== undefined && (
        <SessionDialog
          {...week}
          session={session}
          onClose={() => {
            setOpened(undefined);
          }}
        />
      )}
    </>
  );
}

function PlanNew({ studio, today, days }: Week) {
  const texts = useMessages().schedulePage;
  const [isOpen, setIsOpen] = useState(false);
  const asked = useAsked('add');
  return (
    <>
      <Button
        onPress={() => {
          setIsOpen(true);
        }}
      >
        {texts.plan}
      </Button>
      {(isOpen || asked.isAsked) && (
        <NewDialog
          studio={studio}
          day={days.includes(today) ? today : (days[0] ?? today)}
          onClose={() => {
            setIsOpen(false);
            asked.onClosed();
          }}
        />
      )}
    </>
  );
}

function useCard({ studio_id, rooms }: Studio): (session: Session) => Card {
  const { schedulePage: texts, deskPage } = useMessages();
  const language = useLanguage();
  const isOwn = useIsOwn();
  const { nameOf } = useOffer();
  const { outcome } = useRead('/api/v1/instructors/staff', { studio_id });
  const staff = outcome?.type === 'ok' ? outcome.value.items : [];
  return (session) => {
    const { session_id, service_id, when, state, plan, booked, kept, waiting } = session;
    const instructor = staff.find(({ person_id }) => person_id === plan.instructor_id);
    const facts = [
      state === 'open' ? undefined : texts.states[state],
      instructor && fullName(instructor),
      rooms.find(({ room_id }) => room_id === plan.room_id)?.name,
      `${texts.minutes(plan.minutes)} · ${deskPage.booked(booked - kept, plan.capacity + plan.online_capacity)}`,
      waiting > 0 ? deskPage.waiting(waiting) : undefined,
    ];
    return {
      id: session_id,
      day: when.day,
      title: `${timeText(when.time, language)} ${nameOf(service_id)}`,
      lines: facts.filter((fact) => fact !== undefined),
      isOff: state === 'cancelled',
      mark: isOwn(session) ? texts.yours : undefined,
    };
  };
}
