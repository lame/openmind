import { useEffect, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import { DeskTabs, useDeskPages } from '../../parts/desk-tabs.tsx';
import { FindAtDesk } from '../../parts/find-at-desk.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Failed } from '../../parts/form.tsx';
import { OwnStudio, type Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useOfficeOptions, useStaff } from '../../parts/staff.ts';
import type { Place } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import {
  Button,
  isDialogOpen,
  Item,
  List,
  Note,
  Page,
  Row,
  Section,
  StepTo,
  Urgent,
} from '../../ui/page.tsx';
import { Panes } from '../../ui/panes.tsx';
import { Arrival, type Arrived, useArriving } from './arrival.tsx';
import { OneSession } from './one-session.tsx';
import { PersonHere } from './person-here.tsx';

type Session = Schemas['OfficeSession'];

/** What the address says: where, which day, and which session or person is open. */
export interface DeskPlace extends Place {
  readonly session?: string | undefined;
  readonly person?: string | undefined;
}

/** Which class stood there last when nobody chose one. */
type Holding = ReturnType<typeof useState<string>>;

interface Going {
  readonly place: DeskPlace;
  readonly onGo: (place: DeskPlace) => void;
}

/** The day of the address, if it has one. An address that says "no day" would have an empty one. */
const onDay = ({ day }: DeskPlace): Pick<DeskPlace, 'day'> => (day === undefined ? {} : { day });

/** The day in order, for the front desk and for whoever teaches. */
export function TodayPage({ place, onGo }: Going) {
  const texts = useMessages().deskPage;
  // Here they stand beside the line that finds people, which is what the day begins with.
  const head = useDeskPages().length === 0 ? undefined : null;
  return (
    <Page title={texts.title} head={head} wide>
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
function Desk({ studio, place, onGo: onLeave }: Going & { studio: Studio }) {
  const { deskPage: texts } = useMessages();
  const me = useMe();
  const [said, setSaid] = useState<Arrived>();
  const arriving = useArriving(studio);
  // What was said is about the one before.
  const onGo = (to: DeskPlace) => {
    setSaid(undefined);
    onLeave(to);
  };
  const { studio_id } = studio;
  // Here, because the day leaves the screen while someone is looked for.
  const holding = useState<string>();
  const day = <Day studio={studio} place={place} onGo={onGo} holding={holding} />;
  const looksUp = can(me, 'bookings.edit', studio_id) && can(me, 'people.view', studio_id);
  const open = (person: string) => {
    onGo({ ...onDay(place), studio: studio_id, person });
  };
  return looksUp ? (
    <FindAtDesk
      studio={studio_id}
      label={texts.find}
      isFirst
      lead={<DeskTabs />}
      onOnly={async (found) => {
        // Enter alone checks nobody in for the evening, or for one of two classes.
        const booking = arriving.surelyFor(found);
        const done = booking && (await arriving.checkIn(found, booking));
        setSaid(done);
        return done !== undefined;
      }}
      deeds={(found, clear) => (
        <Arrival studio={studio} found={found} onDone={setSaid} onOpen={open} clear={clear} />
      )}
      onAdded={open}
    >
      <Said arrived={said} onOpen={open} />
      <Failed failure={arriving.failure} />
      {day}
    </FindAtDesk>
  ) : (
    <>
      <DeskTabs />
      {day}
    </>
  );
}

/** Who is here now. That a form is missing too: whoever pressed Enter may not have read it before. */
function Said({
  arrived,
  onOpen,
}: {
  arrived: Arrived | undefined;
  onOpen: (person: string) => void;
}) {
  const texts = useMessages().deskPage;
  const person = arrived?.unsigned;
  return (
    <Row>
      <div role="status">
        {arrived?.said}
        {person !== undefined && (
          <>
            {' '}
            <Urgent>{texts.formMissing}</Urgent>
          </>
        )}
      </div>
      {person !== undefined && (
        <Button
          quiet
          said={`${texts.openThem}: ${fullName(person)}`}
          onPress={() => {
            onOpen(person.person_id);
          }}
        >
          {texts.openThem}
        </Button>
      )}
    </Row>
  );
}

function Day({ studio, place, onGo, holding }: Going & { studio: Studio; holding: Holding }) {
  const language = useLanguage();
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const me = useMe();
  const { studio_id } = studio;
  const today = dayIn(studio.time_zone, now());
  const day = place.day ?? today;
  const worksDesk = can(me, 'bookings.edit', studio_id);
  const reading = useRead('/api/v1/schedule/office', {
    studio_id,
    from: day,
    to: day,
  });
  // An instructor sees who comes to their own sessions, and nobody else's.
  const shown = (reading.outcome?.type === 'ok' ? reading.outcome.value.items : []).filter(
    ({ state, plan }) => state !== 'draft' && (worksDesk || plan.instructor_id === me?.person_id),
  );
  const next = useNext(shown, holding);
  const chosen = shown.find(({ session_id }) => session_id === place.session);
  const isLost = place.session !== undefined && chosen === undefined;
  // Another one in place of what the address names would be taken for it.
  const opened = isLost ? undefined : (chosen ?? next);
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
      {() => (
        <Panes
          open={place.person ?? chosen?.session_id}
          back={back}
          list={
            <Section
              title={dayText(day, language)}
              beside={
                <DaySteps
                  day={day}
                  onDay={(to) => {
                    go({ day: to });
                  }}
                />
              }
            >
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
      )}
    </Shown>
  );
}

/** What the desk has to do with now: what is on, or what comes next. */
function nextOf(sessions: readonly Session[], now: Date): Session | undefined {
  const open = sessions.filter(({ state }) => state !== 'cancelled');
  return open.find(({ when }) => new Date(when.ends_at) > now) ?? open[0];
}

/** So long after its end, a class still stands there: people pay on their way out. */
const AFTER = 10 * 60 * 1_000;
const LOOK = 30 * 1_000;

/**
 * The same, but what stands there does not make way while someone works with it. The next class
 * would take an open form with it, and the sale that is in it.
 */
function useNext(sessions: readonly Session[], [held, setHeld]: Holding): Session | undefined {
  const { now } = usePlatform();
  const [, look] = useState(0);
  // On a quiet day nothing else would draw it again when its time is over.
  useEffect(() => {
    const timer = setInterval(() => {
      look((times) => times + 1);
    }, LOOK);
    return () => {
      clearInterval(timer);
    };
  }, []);
  const last = sessions.find(({ session_id }) => session_id === held);
  const isStill = last !== undefined && now().getTime() - Date.parse(last.when.ends_at) < AFTER;
  const next = last !== undefined && (isStill || isDialogOpen()) ? last : nextOf(sessions, now());
  const standing = next?.session_id;
  useEffect(() => {
    if (standing !== undefined) {
      setHeld(standing);
    }
  }, [standing, setHeld]);
  return next;
}

function DaySteps({ day, onDay }: { day: string; onDay: (day: string | undefined) => void }) {
  const texts = useMessages().deskPage;
  const go = (to: string | undefined) => () => {
    onDay(to);
  };
  return (
    <>
      <StepTo to="before" said={texts.dayBefore} onPress={go(later(day, -1))} />
      <Button quiet onPress={go(undefined)}>
        {texts.now}
      </Button>
      <StepTo to="after" said={texts.dayAfter} onPress={go(later(day, 1))} />
    </>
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
