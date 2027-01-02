import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { useIsNarrow } from '../../parts/narrow.ts';
import { can, useMe } from '../../parts/me.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useWeek } from '../../parts/week-of-studio.tsx';
import { Page } from '../../ui/page.tsx';
import { type Leaving, useLeaving } from '../../ui/side-panel.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { type Session, type StaffLine } from './columns.ts';
import { ListView } from './list-view.tsx';
import { MonthGrid } from './month-grid.tsx';
import type { CalendarPlace, View } from './place.ts';
import { shownDays } from './shown-days.ts';
import { SessionPanel } from './session-panel.tsx';
import { TimeGrid } from './time-grid.tsx';
import { Tools } from './tools.tsx';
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

function Office({ studios, studio, today, place, canEdit, onGo }: OfficeProps) {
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
  const panel = useOfficePanel({
    place,
    days,
    session,
    loading,
    leaving,
    go,
  });
  const { panelSession, moved, savedId, send, onStep, onClose, onShowDay, onSaved, onClearSaved } =
    panel;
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
        staff={staff}
        sessionDay={sessionDay}
        onGo={send}
      />
      {studio.time_zone !== timeZone && (
        <p className={style['zone']}>{messages.schedulePage.clock(studio.time_zone)}</p>
      )}
      {loading && (
        <p role="status" className={style['heard']}>
          {messages.loading}
        </p>
      )}
      <div className={style['work']}>
        <div className={style['grid']}>
          {outcome !== undefined && outcome.type !== 'ok' ? (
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
              onOpen={(id) => {
                openAt(place.session, id, send);
              }}
              onDay={(next) => {
                send({ view: 'day', day: next, session: undefined });
              }}
            />
          )}
        </div>
        {panelSession !== undefined && (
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
            onStep={onStep}
            onClose={onClose}
            onShowDay={onShowDay}
          />
        )}
      </div>
    </div>
  );
}

function focusStop(id: string): void {
  for (const one of document.querySelectorAll('[data-stop]')) {
    if (one instanceof HTMLElement && one.getAttribute('data-stop') === id) {
      one.focus();
      return;
    }
  }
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
    setMoved(false);
    setKept(undefined);
    setSavedId(undefined);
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
  };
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
  readonly onOpen: (id: string) => void;
  readonly onDay: (day: string) => void;
}) {
  const { studio, place, view, day, days, sessions, staff, today, isBusy, onOpen, onDay } = input;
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
