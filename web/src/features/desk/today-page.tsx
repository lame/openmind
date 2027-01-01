import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { FindAtDesk } from '../../parts/find-at-desk.tsx';
import { can, useMe } from '../../parts/me.ts';
import { NotLiveYet } from '../../parts/not-live.tsx';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import type { Place } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';
import { Panes } from '../../ui/panes.tsx';
import { Arrival, useArriving } from './arrival.tsx';
import { OneSession } from './one-session.tsx';
import { PersonHere } from './person-here.tsx';

type Session = Schemas['OfficeSession'];

/** What the address says: where, which day, and which session or person is open. */
export interface DeskPlace extends Place {
  readonly session?: string | undefined;
  readonly person?: string | undefined;
}

interface Going {
  readonly place: DeskPlace;
  readonly onGo: (place: DeskPlace) => void;
}

/** The day of the address, if it has one. An address that says "no day" would have an empty one. */
const onDay = ({ day }: DeskPlace): Pick<DeskPlace, 'day'> => (day === undefined ? {} : { day });

/** The day in order, for the front desk and for whoever teaches. */
export function TodayPage({ place, onGo }: Going) {
  const texts = useMessages().deskPage;
  return (
    <Page title={texts.title} wide>
      <NotLiveYet />
      <OwnStudio
        chosen={place.studio}
        onPick={(studio) => {
          onGo({ ...onDay(place), studio });
        }}
      >
        {(studio) => <Desk key={studio.studio_id} studio={studio} place={place} onGo={onGo} />}
      </OwnStudio>
    </Page>
  );
}

/** Whoever works the desk finds people first. Whoever only teaches sees their own day. */
function Desk({ studio, place, onGo }: Going & { studio: Studio }) {
  const { deskPage: texts } = useMessages();
  const me = useMe();
  const [said, setSaid] = useState('');
  const arriving = useArriving(studio);
  const { studio_id } = studio;
  const day = <Day studio={studio} place={place} onGo={onGo} />;
  const looksUp = can(me, 'bookings.edit', studio_id) && can(me, 'people.view', studio_id);
  const open = (person: string) => {
    onGo({ ...onDay(place), studio: studio_id, person });
  };
  return looksUp ? (
    <FindAtDesk
      studio={studio_id}
      label={texts.find}
      isFirst
      onOnly={async (found) => {
        const booking = arriving.cameFor(found);
        // In the morning, nobody is checked in for the evening by Enter alone.
        const done =
          booking && arriving.isNear(booking) ? await arriving.checkIn(found, booking) : undefined;
        setSaid(done ?? '');
        return done !== undefined;
      }}
      deeds={(found, clear) => (
        <Arrival studio={studio} found={found} onDone={setSaid} onOpen={open} clear={clear} />
      )}
      onAdded={open}
    >
      <p role="status">{said}</p>
      {day}
    </FindAtDesk>
  ) : (
    day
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
  const back = (
    <Button
      quiet
      onPress={() => {
        go({});
      }}
    >
      {texts.toDay}
    </Button>
  );
  return (
    <Shown reading={reading}>
      {({ items }) => {
        // An instructor sees who comes to their own sessions, and nobody else's.
        const shown = items.filter(
          ({ state, plan }) =>
            state !== 'draft' && (worksDesk || plan.instructor_id === me?.person_id),
        );
        const chosen = shown.find(({ session_id }) => session_id === place.session);
        const opened = chosen ?? nextOf(shown, now());
        return (
          <Panes
            isOpen={chosen !== undefined || place.person !== undefined}
            back={back}
            list={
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
                      isOpen={place.person === undefined && session === opened}
                      onOpen={() => {
                        go({ session: session.session_id });
                      }}
                    />
                  ))}
                </List>
              </Section>
            }
          >
            {place.person !== undefined && worksDesk ? (
              <PersonHere key={place.person} studio={studio} person={place.person} />
            ) : (
              opened !== undefined && (
                <OneSession
                  key={opened.session_id}
                  studio={studio}
                  session={opened}
                  worksDesk={worksDesk}
                  onPerson={(person) => {
                    go({ session: opened.session_id, person });
                  }}
                />
              )
            )}
          </Panes>
        );
      }}
    </Shown>
  );
}

/** What the desk has to do with now: what is on, or what comes next. */
function nextOf(sessions: readonly Session[], now: Date): Session | undefined {
  const open = sessions.filter(({ state }) => state !== 'cancelled');
  return open.find(({ when }) => new Date(when.ends_at) > now) ?? open[0];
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
  isOpen,
  onOpen,
}: {
  studio: Studio;
  session: Session;
  isOpen: boolean;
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
    <Item>
      <Button plain on={isOpen} said={`${title}: ${texts.whoComes}`} onPress={onOpen}>
        {title}
      </Button>
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}
