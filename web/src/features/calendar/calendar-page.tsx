import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { useIsNarrow } from '../../parts/narrow.ts';
import { can, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { type HourPerson, useWhoseHours } from '../../parts/whose-hours.ts';
import { useWeek } from '../../parts/week-of-studio.tsx';
import { Page } from '../../ui/page.tsx';
import { type Leaving, useLeaving } from '../../ui/side-panel.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { type Column, type Session, type StaffLine, layoutOf } from './columns.ts';
import { useHeldPart } from './held.ts';
import { HoursOffice } from './hours-office.tsx';
import { ListView } from './list-view.tsx';
import { MonthGrid } from './month-grid.tsx';
import { MoveQuestion } from './move-question.tsx';
import { MovingRefusal, SessionMovingBar } from './moving-bar.tsx';
import { PlanPanel } from './plan-panel.tsx';
import { focusStop } from './focus-stop.ts';
import type { CalendarPlace, View } from './place.ts';
import { teachersOf } from './place.ts';
import { shownDays } from './shown-days.ts';
import { SessionPanel } from './session-panel.tsx';
import { TimeGrid } from './time-grid.tsx';
import { Tools } from './tools.tsx';
import { UndoLine } from './undo-line.tsx';
import type { Moving } from './use-moving.ts';
import { useMoving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';
import { usePlanning } from './use-planning.ts';
import style from './calendar-page.module.css';

/** The calendar of a studio, as its staff read it. */
export function CalendarPage({
  place,
  onGo,
}: {
  place: CalendarPlace;
  onGo: (place: CalendarPlace) => void;
}) {
  const messages = useMessages();
  return (
    <Page title={messages.schedulePage.title} head={null} wide fills>
      <div className={style['content']}>
        <Shown reading={useRead('/api/v1/places')}>
          {({ items }) => (
            <Weeks
              studios={items.filter(({ state }) => state !== 'closed').map(toStudio)}
              place={place}
              onGo={onGo}
            />
          )}
        </Shown>
      </div>
    </Page>
  );
}

const toStudio = ({ studio, rooms }: Schemas['StudioPlaces']): Studio => ({ ...studio, rooms });

function Weeks({
  studios,
  place,
  onGo,
}: {
  readonly studios: readonly Studio[];
  readonly place: CalendarPlace;
  readonly onGo: (place: CalendarPlace) => void;
}) {
  const me = useMe();
  // Someone who works in one studio is not shown the calendar of another.
  const own = studios.filter(({ studio_id }) => can(me, 'schedule.view', studio_id));
  // Without a choice, one that they also plan.
  const planned = studios.find(({ studio_id }) => can(me, 'schedule.edit', studio_id));
  const { studio, today } = useWeek(own, {
    ...place,
    studio: place.studio ?? planned?.studio_id,
  });
  return studio === undefined ? null : (
    <Office
      studios={own}
      studio={studio}
      today={today}
      place={place}
      canEdit={can(me, 'schedule.edit', studio.studio_id)}
      mayBook={
        can(me, 'bookings.edit', studio.studio_id) && can(me, 'people.view', studio.studio_id)
      }
      onGo={onGo}
    />
  );
}

interface OfficeProps {
  readonly studios: readonly Studio[];
  readonly studio: Studio;
  readonly today: string;
  readonly place: CalendarPlace;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly onGo: (place: CalendarPlace) => void;
}

const useOffice = (studioId: string, days: readonly string[]) =>
  useRead('/api/v1/schedule/office', {
    studio_id: studioId,
    from: days[0] ?? '',
    to: days.at(-1) ?? '',
  });

function viewOf(
  place: CalendarPlace,
  today: string,
  isNarrow: boolean,
): { readonly view: View; readonly day: string; readonly days: readonly string[] } {
  const view: View = place.view ?? (isNarrow ? 'day' : 'week');
  const day = place.day ?? today;
  return { view, day, days: shownDays(view, day, isNarrow) };
}

const sessionsOf = (outcome: ReturnType<typeof useOffice>['outcome']): readonly Session[] =>
  outcome?.type === 'ok' ? outcome.value.items : [];

function Office(props: OfficeProps) {
  const whose = useWhoseHours(props.studio);
  const person =
    props.place.hours === undefined
      ? undefined
      : whose.people.find((one) => one.person_id === props.place.hours);
  if (person !== undefined) {
    return (
      <HoursOffice
        studio={props.studio}
        today={props.today}
        place={props.place}
        person={person}
        people={whose.people}
        onGo={props.onGo}
      />
    );
  }
  if (props.place.hours !== undefined && !whose.isRead) {
    return <LoadingOffice />;
  }
  return <CalendarOffice {...props} people={whose.people} />;
}

function LoadingOffice() {
  const messages = useMessages();
  return (
    <div className={style['office']}>
      <p aria-live="polite" className={style['heard']}>
        {messages.loading}
      </p>
    </div>
  );
}

interface CalendarOfficeProps extends OfficeProps {
  readonly people: readonly HourPerson[];
}

function CalendarOffice(input: CalendarOfficeProps) {
  const { studios, studio, today, place, canEdit, mayBook, onGo, people } = input;
  const messages = useMessages();
  const isNarrow = useIsNarrow();
  const { timeZone } = usePlatform();
  const { view, day, days } = viewOf(place, today, isNarrow);
  const reading = useOffice(studio.studio_id, days);
  const { outcome } = reading;
  const sessions = sessionsOf(outcome);
  const staff = useStaffOf(studio.studio_id);
  const session = sessions.find(({ session_id }) => session_id === place.session);
  const sessionDay = session?.when.day;
  const leaving = useLeaving();
  const loading = outcome === undefined;
  const go = (change: Partial<CalendarPlace>) => {
    onGo({ ...place, studio: studio.studio_id, ...change });
  };
  const panel = useOfficePanel({ place, days, session, loading, leaving, go });
  const moving = useMoving({
    studio,
    staff,
    sessions,
    days,
    day,
    view,
    isNarrow,
    canEdit,
    go: panel.send,
    focusStop,
  });
  const { send } = panel;
  const planning = usePlanning({
    studio,
    sessions,
    days,
    today,
    canEdit,
    mayBook,
    leaving,
    go,
    hasSession: panel.panelSession !== undefined || place.session !== undefined,
    closeSession: (change) => {
      panel.closeQuietly();
      go({ session: undefined, ...change });
    },
    focusStop,
    said: moving.said,
  });
  const onMove = moveOf({
    panelSession: panel.panelSession,
    moving,
    leaving,
    closing: panel.closeQuietly,
    view,
    isNarrow,
    go,
  });
  const columns = gridColumns({ view, days, place, isNarrow, staff, studio, sessions });
  const onOpen = (id: string) => {
    openAtId({ moving, planning, leaving, current: place.session, id, send });
  };
  const onHours = (personId: string) => {
    toHours({ personId, moving, panel, planning, leaving, go });
  };
  return (
    <div className={style['office']}>
      <Tools
        studio={studio}
        studios={studios}
        place={place}
        view={view}
        day={day}
        days={days}
        today={today}
        isNarrow={isNarrow}
        canEdit={canEdit}
        mayBook={mayBook}
        staff={staff}
        sessionDay={sessionDay}
        hoursPeople={people}
        onGo={goWith({ planning, leaving, send })}
        onPlan={(opener) => {
          takeBack(moving);
          planning.openFromButton(opener);
        }}
        onHours={onHours}
      />
      {studio.time_zone !== timeZone && (
        <p className={style['zone']}>{messages.schedulePage.clock(studio.time_zone)}</p>
      )}
      {loading && (
        <p aria-live="polite" className={style['heard']}>
          {messages.loading}
        </p>
      )}
      <Heard moving={moving} />
      <OfficeWork
        studio={studio}
        place={place}
        view={view}
        day={day}
        days={days}
        sessions={sessions}
        staff={staff}
        today={today}
        loading={loading}
        reading={reading}
        canEdit={canEdit}
        mayBook={mayBook}
        leaving={leaving}
        moving={moving}
        planning={planning}
        columns={columns}
        panel={panel}
        onMove={onMove}
        onOpen={onOpen}
      />
    </div>
  );
}

function OfficeWork(input: {
  readonly studio: Studio;
  readonly place: CalendarPlace;
  readonly view: View;
  readonly day: string;
  readonly days: readonly string[];
  readonly sessions: readonly Session[];
  readonly staff: readonly StaffLine[];
  readonly today: string;
  readonly loading: boolean;
  readonly reading: ReturnType<typeof useOffice>;
  readonly canEdit: boolean;
  readonly mayBook: boolean;
  readonly leaving: Leaving;
  readonly moving: Moving;
  readonly planning: Planning;
  readonly columns: readonly Column[];
  readonly panel: ReturnType<typeof useOfficePanel>;
  readonly onMove?: (() => void) | undefined;
  readonly onOpen: (id: string) => void;
}) {
  const { studio, place, view, day, days, sessions, staff, today, loading, reading } = input;
  const { canEdit, mayBook, leaving, moving, planning, columns, panel, onOpen, onMove } = input;
  const { panelSession, moved, savedId, send, onSaved, onClearSaved, onClose, onShowDay } = panel;
  return (
    <div className={style['work']} data-moving-area="">
      <div className={style['grid']}>
        {reading.outcome !== undefined && reading.outcome.type !== 'ok' ? (
          <Shown reading={reading}>{() => null}</Shown>
        ) : (
          <CalendarView
            studio={studio}
            place={place}
            view={view}
            day={day}
            days={days}
            sessions={sessions}
            staff={staff}
            today={today}
            isBusy={loading}
            moving={moving}
            planning={planning}
            onOpen={onOpen}
            onDay={(next) => {
              send({ view: 'day', day: next, session: undefined });
            }}
          />
        )}
      </div>
      {panelSession !== undefined && planning.open === undefined && (
        <SessionPanel
          studio={studio}
          session={panelSession}
          sessions={sessions}
          place={place}
          today={today}
          canEdit={canEdit}
          leaving={leaving}
          wasMoved={moved}
          isSaved={savedId === panelSession.session_id}
          onSaved={onSaved}
          onClearSaved={onClearSaved}
          onStep={(id) => {
            takeBack(moving);
            panel.onStep(id);
          }}
          onClose={onClose}
          onShowDay={onShowDay}
          onMove={onMove}
          onCopy={() => {
            planning.openCopy(panelSession);
          }}
        />
      )}
      {planning.open !== undefined && (
        <PlanPanel
          studio={studio}
          staff={staff}
          sessions={sessions}
          open={planning.open}
          canEdit={canEdit}
          mayBook={mayBook}
          planning={planning}
          moving={moving}
          leaving={leaving}
        />
      )}
      <div className={style['lower']} data-lower="">
        <UndoLine moving={moving} studio={studio} staff={staff} sessions={sessions} />
        <SessionMovingBar
          moving={moving}
          studio={studio}
          staff={staff}
          sessions={sessions}
          columns={columns}
          isMonth={view === 'month'}
        />
        <MovingRefusal moving={moving} />
      </div>
      <MoveQuestion
        moving={moving}
        studio={studio}
        staff={staff}
        sessions={sessions}
        today={today}
      />
    </div>
  );
}

function Heard({ moving }: { readonly moving: Moving }) {
  const said = useHeldPart(moving.said, (one) => one);
  return (
    <p role="status" className={style['heard']}>
      {said}
    </p>
  );
}

function takeBack(moving: Moving): void {
  if (moving.store.get()?.by === 'keys') {
    moving.leave();
  }
}

/** Goes on, and takes away what is being planned with the rooms and people of another studio. */
function goWith(input: {
  readonly planning: Planning;
  readonly leaving: Leaving;
  readonly send: Send;
}): (change: Partial<CalendarPlace>) => void {
  const { planning, leaving, send } = input;
  return (change) => {
    if (planning.open === undefined || change.studio === undefined) {
      send(change);
      return;
    }
    leaving.leave(() => {
      planning.closeQuietly();
      send(change);
    });
  };
}

function toHours(input: {
  readonly personId: string;
  readonly moving: Moving;
  readonly panel: ReturnType<typeof useOfficePanel>;
  readonly planning: Planning;
  readonly leaving: Leaving;
  readonly go: (change: Partial<CalendarPlace>) => void;
}): void {
  const run = () => {
    takeBack(input.moving);
    input.panel.closeQuietly();
    if (input.planning.open !== undefined) {
      input.planning.closeQuietly();
    }
    input.go({ hours: input.personId, session: undefined });
  };
  if (input.panel.panelSession !== undefined || input.planning.open !== undefined) {
    input.leaving.leave(run);
  } else {
    run();
  }
}

function openAtId(input: {
  readonly moving: Moving;
  readonly planning: Planning;
  readonly leaving: Leaving;
  readonly current: string | undefined;
  readonly id: string;
  readonly send: Send;
}): void {
  takeBack(input.moving);
  if (input.planning.open !== undefined) {
    input.leaving.leave(() => {
      input.planning.closeQuietly();
      openAt(input.current, input.id, input.send);
    });
    return;
  }
  openAt(input.current, input.id, input.send);
}

function gridColumns(input: {
  readonly view: View;
  readonly days: readonly string[];
  readonly place: CalendarPlace;
  readonly isNarrow: boolean;
  readonly staff: readonly StaffLine[];
  readonly studio: Studio;
  readonly sessions: readonly Session[];
}): readonly Column[] {
  if (input.view !== 'day' && input.view !== 'week') {
    return [];
  }
  return layoutOf({
    view: input.view,
    days: input.days,
    by: input.place.by ?? 'teacher',
    isNarrow: input.isNarrow,
    staff: input.staff,
    rooms: input.studio.rooms,
    teachers: teachersOf(input.place),
    room: input.place.room,
    sessions: input.sessions,
  }).columns;
}

const keepsSession = (current: string | undefined, change: Partial<CalendarPlace>): boolean =>
  !('studio' in change) && (!('session' in change) || change.session === current);

const shownSession = (
  isLoading: boolean,
  id: string | undefined,
  session: Session | undefined,
  kept: Session | undefined,
): Session | undefined =>
  session ?? (isLoading && id !== undefined && kept?.session_id === id ? kept : undefined);

function useOfficePanel(input: {
  readonly place: CalendarPlace;
  readonly days: readonly string[];
  readonly session: Session | undefined;
  readonly loading: boolean;
  readonly leaving: Leaving;
  readonly go: (change: Partial<CalendarPlace>) => void;
}) {
  const { place, days, session, loading, leaving, go } = input;
  const [moved, setMoved] = useState(false);
  const [kept, setKept] = useState<Session>();
  const [savedId, setSavedId] = useState<string>();
  const panelSession = shownSession(loading, place.session, session, kept);
  const returnTo = useRef<string | undefined>(undefined);
  useEffect(() => {
    if (panelSession !== undefined) {
      return;
    }
    const last = returnTo.current;
    returnTo.current = undefined;
    if (last !== undefined) {
      focusStop(last);
    }
  }, [panelSession]);
  const closeQuietly = () => {
    setMoved(false);
    setKept(undefined);
    setSavedId(undefined);
  };
  const send = (change: Partial<CalendarPlace>, isStep = false) => {
    if (keepsSession(place.session, change)) {
      if (panelSession !== undefined) {
        setKept(panelSession);
      }
    } else {
      setKept(undefined);
      setSavedId(undefined);
    }
    sendTo({ session: panelSession, leaving, go, setMoved }, change, isStep);
  };
  const onStep = (id: string) => {
    send({ session: id }, true);
  };
  const onClose = () => {
    if (panelSession !== undefined) {
      returnTo.current = panelSession.session_id;
    }
    closeQuietly();
    go({ session: undefined });
  };
  const onShowDay = (next: string) => {
    if (panelSession !== undefined) {
      showDay({ next, days, session: panelSession, setKept, go });
    }
  };
  const onSaved = () => {
    if (panelSession !== undefined) {
      setSavedId(panelSession.session_id);
    }
  };
  const onClearSaved = () => {
    setSavedId(undefined);
  };
  return {
    panelSession,
    moved,
    savedId,
    send,
    onStep,
    onClose,
    onShowDay,
    onSaved,
    onClearSaved,
    closeQuietly,
  };
}

function moveOf(input: {
  readonly panelSession: Session | undefined;
  readonly moving: Moving;
  readonly leaving: Leaving;
  readonly closing: () => void;
  readonly view: View;
  readonly isNarrow: boolean;
  readonly go: (change: Partial<CalendarPlace>) => void;
}): (() => void) | undefined {
  const { panelSession, moving, leaving, closing, view, isNarrow, go } = input;
  if (panelSession === undefined || moving.reachOf(panelSession) === 'none') {
    return undefined;
  }
  return () => {
    takeBack(moving);
    moveFromPanel({ leaving, closing, moving, target: panelSession, view, isNarrow, go });
  };
}

function moveFromPanel(input: {
  readonly leaving: Leaving;
  readonly closing: () => void;
  readonly moving: Moving;
  readonly target: Session;
  readonly view: View;
  readonly isNarrow: boolean;
  readonly go: (change: Partial<CalendarPlace>) => void;
}): void {
  const { leaving, closing, moving, target, view, isNarrow, go } = input;
  leaving.leave(() => {
    const needsDay = view === 'list' || (view === 'month' && isNarrow);
    const change: Partial<CalendarPlace> = needsDay
      ? { day: target.when.day, view: isNarrow ? 'day' : 'week', session: undefined }
      : { session: undefined };
    closing();
    go(change);
    moving.lift(target, 'keys');
  });
}

type Send = (change: Partial<CalendarPlace>, isStep?: boolean) => void;

function sendTo(
  input: {
    readonly session: Session | undefined;
    readonly leaving: Leaving;
    readonly go: (change: Partial<CalendarPlace>) => void;
    readonly setMoved: (moved: boolean) => void;
  },
  change: Partial<CalendarPlace>,
  isStep = false,
): void {
  const run = () => {
    input.setMoved(isStep);
    input.go(change);
  };
  if (input.session === undefined || keepsSession(input.session.session_id, change)) {
    run();
    return;
  }
  input.leaving.leave(run);
}

const openAt = (current: string | undefined, id: string, send: Send): void => {
  if (id !== current) {
    send({ session: id });
  }
};

function showDay(input: {
  readonly next: string;
  readonly days: readonly string[];
  readonly session: Session;
  readonly setKept: (session: Session) => void;
  readonly go: (change: Partial<CalendarPlace>) => void;
}): void {
  if (!input.days.includes(input.next)) {
    input.setKept(input.session);
    input.go({ day: input.next, session: input.session.session_id });
  }
}

function useStaffOf(studioId: string): readonly StaffLine[] {
  const { outcome } = useRead('/api/v1/instructors/staff', { studio_id: studioId });
  return outcome?.type === 'ok' ? outcome.value.items : [];
}

function CalendarView(input: {
  readonly studio: Studio;
  readonly place: CalendarPlace;
  readonly view: View;
  readonly day: string;
  readonly days: readonly string[];
  readonly sessions: readonly Session[];
  readonly staff: readonly StaffLine[];
  readonly today: string;
  readonly isBusy: boolean;
  readonly moving: Moving;
  readonly planning: Planning;
  readonly onOpen: (id: string) => void;
  readonly onDay: (day: string) => void;
}) {
  const { studio, place, view, day, days, sessions, staff, today, isBusy, moving } = input;
  const { planning, onOpen, onDay } = input;
  switch (view) {
    case 'day':
    case 'week':
      return (
        <TimeGrid
          studio={studio}
          place={place}
          view={view}
          day={day}
          days={days}
          sessions={sessions}
          staff={staff}
          today={today}
          isBusy={isBusy}
          moving={moving}
          planning={planning}
          onOpen={onOpen}
          onDay={onDay}
        />
      );
    case 'month':
      return (
        <MonthGrid
          studio={studio}
          place={place}
          day={day}
          days={days}
          sessions={sessions}
          staff={staff}
          today={today}
          isBusy={isBusy}
          moving={moving}
          onOpen={onOpen}
          onDay={onDay}
        />
      );
    case 'list':
      return (
        <ListView
          studio={studio}
          place={place}
          days={days}
          sessions={sessions}
          today={today}
          isBusy={isBusy}
          onOpen={onOpen}
        />
      );
  }
}
