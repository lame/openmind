import type { ReactNode } from 'react';
import type { Stop } from '../../domain/arrows.ts';
import { drawnSpan, minutesOf } from '../../domain/day-grid.ts';
import { dayText } from '../../domain/days.ts';
import { type Span, sideBySide } from '../../domain/side-by-side.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useIsNarrow, useMedia } from '../../parts/narrow.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { isSessionOver, useBoxFacts } from './box-facts.tsx';
import type { Column, Session, StaffLine } from './columns.ts';
import { byTime, columnIdOf, layoutOf } from './columns.ts';
import { type GridGeometry, GridFrame, useNowAt } from './grid-frame.tsx';
import { type Lifted, useHeldPart } from './held.ts';
import { HeldCopy, PlanCopy } from './held-copy.tsx';
import { NotFree } from './not-free.tsx';
import type { CalendarPlace } from './place.ts';
import { teachersOf } from './place.ts';
import { HeldBox } from './session-box.tsx';
import type { Moving } from './use-moving.ts';
import type { Planning } from './use-planning.ts';

interface TimeGridProps {
  readonly studio: Studio;
  readonly place: CalendarPlace;
  readonly view: 'day' | 'week';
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
}

const SHORT = 34;

const spanOf = (session: Session): Span => {
  const from = minutesOf(session.when.time);
  return { from, to: from + session.plan.minutes };
};

const wholeHours = (spot: { readonly start: number; readonly minutes: number }): string => {
  const from = Math.floor(spot.start / 60) * 60;
  const to = Math.min(1440, Math.ceil((spot.start + spot.minutes) / 60) * 60);
  return `${from} ${to}`;
};

const spanOfKey = (text: string): Span | undefined => {
  if (text === '') {
    return undefined;
  }
  const [from = '', to = ''] = text.split(' ');
  return { from: Number(from), to: Number(to) };
};

function heldHoursOf(held: Lifted | undefined): string {
  if (held === undefined) {
    return '';
  }
  if (held.by !== 'keys') {
    return '';
  }
  return wholeHours(held.to);
}

function layoutFor(props: TimeGridProps, isNarrow: boolean): ReturnType<typeof layoutOf> {
  return layoutOf({
    view: props.view,
    days: props.days,
    by: props.place.by ?? 'teacher',
    isNarrow,
    staff: props.staff,
    rooms: props.studio.rooms,
    teachers: teachersOf(props.place),
    room: props.place.room,
    sessions: props.sessions,
  });
}

function stopsOf(
  columns: readonly Column[],
  sessions: readonly Session[],
  isWeek: boolean,
): readonly Stop[] {
  const stops: Stop[] = [];
  columns.forEach((column, at) => {
    const own = sessions.filter((one) => columnIdOf(one, columns) === column.id).sort(byTime);
    if (isWeek) {
      stops.push({ id: `head:${column.day}`, column: at, at: 0, isHead: true });
    }
    for (const session of own) {
      stops.push({
        id: session.session_id,
        column: at,
        at: minutesOf(session.when.time),
        isHead: false,
      });
    }
  });
  return stops;
}

export interface Placed {
  readonly session: Session;
  readonly top: number;
  readonly height: number;
  readonly left: number;
  readonly width: number;
}

export interface PlacedColumn {
  readonly column: Column;
  readonly items: readonly Placed[];
  readonly widest: number;
}

export function placeColumn(input: {
  readonly column: Column;
  readonly columns: readonly Column[];
  readonly sessions: readonly Session[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly least: number;
}): PlacedColumn {
  const own = input.sessions
    .filter((one) => columnIdOf(one, input.columns) === input.column.id)
    .sort(byTime);
  const spans = own.map((one) => drawnSpan(spanOf(one), input.least));
  const lanes = sideBySide(spans);
  const items = own.map((session, at): Placed => {
    const lane = lanes[at] ?? { lane: 0, lanes: 1 };
    const span = spans[at] ?? { from: 0, to: 0 };
    return {
      session,
      top: ((span.from - input.hours.from) / 60) * input.hourPx,
      height: ((span.to - span.from) / 60) * input.hourPx,
      left: (lane.lane / lane.lanes) * 100,
      width: (1 / lane.lanes) * 100,
    };
  });
  const widest = lanes.reduce((best, one) => Math.max(best, one.lanes), 1);
  return { column: input.column, items, widest };
}

export const leastOf = (isCoarse: boolean, hourPx: number): number =>
  ((isCoarse ? 44 : 24) / hourPx) * 60;

const leastTrackOf = (widest: number, many: boolean, isCoarse: boolean): string => {
  if (!many && !isCoarse) {
    return '0';
  }
  const finger = `${String(46 * widest)}px`;
  if (many && isCoarse) {
    return `max(6rem, ${finger})`;
  }
  return many ? '6rem' : finger;
};

const showRoomOf = (view: 'day' | 'week', isNarrow: boolean, by: string): boolean =>
  view === 'day' && !isNarrow && by === 'teacher';

/** The hours of the day, with the sessions in the columns of a week or of a day. */
export function TimeGrid(props: TimeGridProps) {
  const messages = useMessages();
  const language = useLanguage();
  const isNarrow = useIsNarrow();
  const coarse = useMedia('(pointer: coarse)');
  const nowAt = useNowAt();
  const factsOf = useBoxFacts(props.studio);
  const heldHours = useHeldPart(props.moving.store, heldHoursOf);
  const by = props.place.by ?? 'teacher';
  const layout = layoutFor(props, isNarrow);
  const spans = layout.sessions.map(spanOf);
  const extra = spanOfKey(heldHours);
  const seenSpans = extra === undefined ? spans : [...spans, extra];
  const isWeek = props.view === 'week';
  const stops = stopsOf(layout.columns, layout.sessions, isWeek);
  const overIds = new Set(
    layout.sessions.filter((one) => isSessionOver(one, nowAt)).map((one) => one.session_id),
  );
  const label = stops.length > 0 ? messages.schedulePage.title : dayText(props.day, language);
  const showRoom = showRoomOf(props.view, isNarrow, by);
  const placedOf = (column: Column, geometry: GridGeometry): PlacedColumn =>
    placeColumn({
      column,
      columns: layout.columns,
      sessions: layout.sessions,
      hours: geometry.hours,
      hourPx: geometry.hourPx,
      least: leastOf(coarse, geometry.hourPx),
    });
  const leastWidthOf = (column: Column, geometry: GridGeometry): string => {
    const placed = placedOf(column, geometry);
    return leastTrackOf(placed.widest, layout.columns.length > 3, coarse);
  };
  const renderColumn = (column: Column, geometry: GridGeometry): ReactNode => {
    const placed = placedOf(column, geometry);
    return (
      <>
        <NotFree
          column={column}
          hours={geometry.hours}
          hourPx={geometry.hourPx}
          studio={props.studio}
          moving={props.moving}
          planning={props.planning}
        />
        {placed.items.map((item) => (
          <HeldBox
            key={item.session.session_id}
            store={props.moving.store}
            session={item.session}
            facts={factsOf(item.session, showRoom)}
            isOpen={props.place.session === item.session.session_id}
            onOpen={props.onOpen}
            reach={props.moving.reachOf(item.session)}
            layout={item.height < SHORT ? 'line' : 'box'}
            tabIndex={geometry.tabIndexFor(item.session.session_id)}
            style={{
              position: 'absolute',
              top: item.top,
              height: item.height,
              left: `${String(item.left)}%`,
              width: `${String(item.width)}%`,
            }}
          />
        ))}
      </>
    );
  };
  const overlay = (geometry: GridGeometry): ReactNode => (
    <>
      <HeldCopy
        moving={props.moving}
        columns={layout.columns}
        hours={geometry.hours}
        hourPx={geometry.hourPx}
        bodyHeight={geometry.bodyHeight}
        studio={props.studio}
        staff={props.staff}
        sessions={props.sessions}
      />
      <PlanCopy
        planning={props.planning}
        moving={props.moving}
        columns={layout.columns}
        hours={geometry.hours}
        hourPx={geometry.hourPx}
        bodyHeight={geometry.bodyHeight}
        studio={props.studio}
        staff={props.staff}
        sessions={props.sessions}
      />
    </>
  );
  return (
    <GridFrame
      columns={layout.columns}
      spans={seenSpans}
      isWeek={isWeek}
      today={props.today}
      days={props.days}
      studio={props.studio}
      staff={props.staff}
      isBusy={props.isBusy}
      onDay={props.onDay}
      stops={stops}
      openId={props.place.session}
      isOver={(id) => overIds.has(id)}
      canPlan={props.planning.canPlan}
      moving={props.moving}
      planner={props.planning}
      label={label}
      leastWidthOf={leastWidthOf}
      renderColumn={renderColumn}
      overlay={overlay}
    />
  );
}
