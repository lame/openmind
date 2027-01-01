import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { can, useMe } from '../../parts/me.ts';
import { NotLiveYet } from '../../parts/not-live.tsx';
import { StartedList } from '../../parts/started-list.tsx';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import type { Place } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';
import { OneSession } from './one-session.tsx';

type Session = Schemas['OfficeSession'];

/** What the address says: where, which day, and which session is open. */
export interface DeskPlace extends Place {
  readonly session?: string | undefined;
}

interface Going {
  readonly place: DeskPlace;
  readonly onGo: (place: DeskPlace) => void;
}

/** The day in order, for the front desk and for whoever teaches. */
export function TodayPage({ place, onGo }: Going) {
  const texts = useMessages().deskPage;
  return (
    <Page title={texts.title}>
      <NotLiveYet />
      <StartedList />
      <OwnStudio
        chosen={place.studio}
        onPick={(studio) => {
          onGo({ studio, day: place.day });
        }}
      >
        {(studio) => <Day key={studio.studio_id} studio={studio} place={place} onGo={onGo} />}
      </OwnStudio>
    </Page>
  );
}

function Day({ studio, place, onGo }: Going & { studio: Studio }) {
  const language = useLanguage();
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const me = useMe();
  const { studio_id } = studio;
  const today = dayIn(studio.time_zone, now());
  const day = place.day ?? today;
  const worksDesk = can(me, 'bookings.edit', studio_id);
  const reading = useRead('/api/v1/schedule/office', { studio_id, from: day, to: day });
  const go = (to: Partial<DeskPlace>) => {
    onGo({ studio: studio_id, day, ...to });
  };
  return (
    <Shown reading={reading}>
      {({ items }) => {
        // An instructor sees who comes to their own sessions, and nobody else's.
        const shown = items.filter(
          ({ state, plan }) =>
            state !== 'draft' && (worksDesk || plan.instructor_id === me?.person_id),
        );
        const opened = shown.find(({ session_id }) => session_id === place.session);
        return opened === undefined ? (
          <Section title={dayText(day, language)}>
            <DaySteps
              day={day}
              onDay={(to) => {
                go({ day: to });
              }}
            />
            {shown.length === 0 && <p>{worksDesk ? texts.nothing : texts.nothingYours}</p>}
            <List>
              {shown.map((session) => (
                <Line
                  key={session.session_id}
                  studio={studio}
                  session={session}
                  onOpen={() => {
                    go({ session: session.session_id });
                  }}
                />
              ))}
            </List>
          </Section>
        ) : (
          <OneSession
            studio={studio}
            session={opened}
            worksDesk={worksDesk}
            onBack={() => {
              go({});
            }}
          />
        );
      }}
    </Shown>
  );
}

function DaySteps({ day, onDay }: { day: string; onDay: (day: string | undefined) => void }) {
  const texts = useMessages().deskPage;
  const go = (to: string | undefined) => () => {
    onDay(to);
  };
  return (
    <Row>
      <Button quiet onPress={go(later(day, -1))}>
        {texts.dayBefore}
      </Button>
      <Button quiet onPress={go(undefined)}>
        {texts.now}
      </Button>
      <Button quiet onPress={go(later(day, 1))}>
        {texts.dayAfter}
      </Button>
    </Row>
  );
}

function Line({
  studio,
  session,
  onOpen,
}: {
  studio: Studio;
  session: Session;
  onOpen: () => void;
}) {
  const messages = useMessages();
  const texts = messages.deskPage;
  const language = useLanguage();
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const { nameOf: nameOfStaff } = useStaff(studio.studio_id);
  const { plan, booked, kept, waiting, state } = session;
  const title = `${timeText(session.when.time, language)} ${
    nameOfOption(session.appointment_option_id) ?? nameOf(session.service_id)
  }`;
  const facts = [
    state === 'cancelled' && messages.schedulePage.cancelled,
    nameOfStaff(plan.instructor_id),
    studio.rooms.find(({ room_id }) => room_id === plan.room_id)?.name,
    texts.booked(booked - kept, plan.capacity + plan.online_capacity),
    kept > 0 && texts.kept(kept),
    waiting > 0 && texts.waiting(waiting),
  ];
  return (
    <Item
      actions={
        <Button quiet said={`${texts.whoComes}: ${title}`} onPress={onOpen}>
          {texts.whoComes}
        </Button>
      }
    >
      <strong>{title}</strong>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}
