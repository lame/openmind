import { type RefObject, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Span } from '../../domain/side-by-side.ts';
import { sideBySide } from '../../domain/side-by-side.ts';
import { drawnSpan, hourHeight, hoursShown, minutesOf } from '../../domain/day-grid.ts';
import { dayText, onClock } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import type { Stop } from '../../domain/arrows.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useIsNarrow, useMedia } from '../../parts/narrow.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { type BoxFacts, isSessionOver, shortNameOf, useBoxFacts } from './box-facts.tsx';
import type { Column, Session, StaffLine } from './columns.ts';
import { byTime, columnIdOf, layoutOf } from './columns.ts';
import { dayNumber, hourText, weekdayShort } from './grid-text.ts';
import { type Held, useHeldPart } from './held.ts';
import { HeldCopy, PlanCopy } from './held-copy.tsx';
import type { CalendarPlace } from './place.ts';
import { teachersOf } from './place.ts';
import { HeldBox } from './session-box.tsx';
import { toneStyle } from './tone.ts';
import { useArrows } from './use-arrows.ts';
import type { Moving } from './use-moving.ts';
import { liftWithSpace } from './use-moving.ts';
import type { Planning } from './use-planning.ts';
import { usePointer } from './use-pointer.ts';
import style from './time-grid.module.css';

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

interface Look {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly texts: Messages['calendarPage'];
  readonly language: string;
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

function heldHoursOf(held: Held | undefined): string {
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

function useGridArrows(input: {
  readonly layout: ReturnType<typeof layoutOf>;
  readonly props: TimeGridProps;
  readonly nowAt: Date;
}): {
  readonly gridRef: RefObject<HTMLDivElement | null>;
  readonly tabIndexFor: (id: string) => 0 | -1;
} {
  const { layout, props, nowAt } = input;
  const stops = stopsOf(layout.columns, layout.sessions, props.view === 'week');
  const overIds = new Set(
    layout.sessions.filter((one) => isSessionOver(one, nowAt)).map((one) => one.session_id),
  );
  const arrows = useArrows({
    stops,
    openId: props.place.session,
    isOver: (id) => overIds.has(id),
    space: (id) => liftWithSpace(props.moving, props.sessions, id),
  });
  return { gridRef: arrows.ref, tabIndexFor: arrows.tabIndexFor };
}

const personOf = (
  who: string | null | undefined,
  staff: readonly StaffLine[],
): StaffLine | undefined => (who == null ? undefined : staff.find((one) => one.person_id === who));

const specialLabel = (kind: Column['kind'], texts: Messages['calendarPage']): string => {
  if (kind === 'noTeacher') {
    return texts.noTeacher;
  }
  if (kind === 'otherTeacher') {
    return texts.notInTeam;
  }
  if (kind === 'noRoom') {
    return texts.noRoom;
  }
  return texts.otherRoom;
};

function labelOf(column: Column, look: Look): string {
  if (column.kind === 'day') {
    return dayText(column.day, look.language);
  }
  if (column.kind === 'teacher') {
    const person = personOf(column.who, look.staff);
    return person === undefined ? '' : fullName(person);
  }
  if (column.kind === 'room') {
    return look.studio.rooms.find((one) => one.room_id === column.room)?.name ?? '';
  }
  return specialLabel(column.kind, look.texts);
}

function colorOf(column: Column, staff: readonly StaffLine[]): string | undefined {
  if (column.kind === 'noTeacher') {
    return 'var(--warn)';
  }
  if (column.kind !== 'teacher' || column.who == null) {
    return undefined;
  }
  return teacherColor(
    column.who,
    staff.map((one) => one.person_id),
  );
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

interface Placed {
  readonly session: Session;
  readonly top: number;
  readonly height: number;
  readonly left: number;
  readonly width: number;
}

interface PlacedColumn {
  readonly column: Column;
  readonly items: readonly Placed[];
  readonly widest: number;
}

function placeColumn(input: {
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

const trackOf = (widest: number, many: boolean, isCoarse: boolean): string => {
  if (!many && !isCoarse) {
    return 'minmax(0, 1fr)';
  }
  const narrow = many ? '6rem' : '0px';
  const finger = `${String(46 * widest)}px`;
  const min = many && isCoarse ? `max(${narrow}, ${finger})` : many ? narrow : finger;
  return `minmax(${min}, 1fr)`;
};

const templateOf = (placed: readonly PlacedColumn[], isCoarse: boolean): string => {
  const template = placed.map((one) => trackOf(one.widest, placed.length > 3, isCoarse)).join(' ');
  return template === '' ? 'minmax(0, 1fr)' : template;
};

const leastOf = (isCoarse: boolean, hourPx: number): number => ((isCoarse ? 44 : 24) / hourPx) * 60;

const showRoomOf = (view: 'day' | 'week', isNarrow: boolean, by: string): boolean =>
  view === 'day' && !isNarrow && by === 'teacher';

function useNowAt(): Date {
  const { now } = usePlatform();
  const [at, setAt] = useState(() => now());
  useEffect(() => {
    const timer = window.setInterval(() => {
      setAt(now());
    }, 60_000);
    return () => {
      window.clearInterval(timer);
    };
  }, [now]);
  return at;
}

function useRoom(
  box: RefObject<HTMLDivElement | null>,
  head: RefObject<HTMLDivElement | null>,
): number | null {
  const [room, setRoom] = useState<number | null>(null);
  useLayoutEffect(() => {
    const fit = () => {
      const scroll = box.current;
      if (scroll === null) {
        return;
      }
      setRoom(Math.max(0, scroll.clientHeight - (head.current?.offsetHeight ?? 0)));
    };
    fit();
    if (typeof ResizeObserver === 'undefined') {
      return undefined;
    }
    const sizes = new ResizeObserver(fit);
    if (box.current !== null) {
      sizes.observe(box.current);
    }
    if (head.current !== null) {
      sizes.observe(head.current);
    }
    return () => {
      sizes.disconnect();
    };
  }, [box, head]);
  return room;
}

function useScrollToNow(input: {
  readonly box: RefObject<HTMLDivElement | null>;
  readonly studioId: string;
  readonly days: readonly string[];
  readonly span: Span;
  readonly hourPx: number;
  readonly today: string;
  readonly timeZone: string;
  readonly now: () => Date;
  readonly isReady: boolean;
}): void {
  const { box, studioId, days, span, hourPx, today, timeZone, now, isReady } = input;
  const from = span.from;
  const done = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    const key = `${studioId}|${days.join(',')}`;
    if (!isReady || done.current === key) {
      return;
    }
    const scroll = box.current;
    if (scroll === null) {
      return;
    }
    const clock = onClock(timeZone, now());
    if (days.includes(today) && clock.day === today) {
      const at = minutesOf(clock.time);
      scroll.scrollTo({ top: Math.max(0, ((at - 60 - from) / 60) * hourPx) });
    } else {
      scroll.scrollTo({ top: 0 });
    }
    done.current = key;
  });
}

interface HeadProps {
  readonly column: Column;
  readonly look: Look;
  readonly isWeek: boolean;
  readonly isToday: boolean;
  readonly tabIndex: number;
  readonly onDay: (day: string) => void;
}

function WeekHead({ column, look, isToday, tabIndex, onDay }: HeadProps) {
  const label = labelOf(column, look);
  const short = weekdayShort(column.day, look.language);
  const number = dayNumber(column.day, look.language);
  return (
    <button
      type="button"
      className={`${style['head']} ${isToday ? style['today'] : ''}`}
      aria-label={`${short} ${number}, ${label}`}
      aria-current={isToday ? 'date' : undefined}
      data-stop={`head:${column.day}`}
      tabIndex={tabIndex}
      onClick={() => {
        onDay(column.day);
      }}
    >
      <span>{short}</span> <span>{number}</span>
    </button>
  );
}

function DayHead({ column, look, isToday }: Pick<HeadProps, 'column' | 'look' | 'isToday'>) {
  const label = labelOf(column, look);
  const person = column.kind === 'teacher' ? personOf(column.who, look.staff) : undefined;
  const name = person === undefined ? label : shortNameOf(person, look.staff);
  const square = column.kind === 'teacher' || column.kind === 'noTeacher';
  return (
    <div
      className={`${style['head']} ${isToday ? style['today'] : ''}`}
      aria-current={isToday ? 'date' : undefined}
    >
      {square && (
        <span
          className={style['square']}
          style={toneStyle(colorOf(column, look.staff))}
          aria-hidden="true"
        />
      )}
      <span>{name}</span>
    </div>
  );
}

function Head(props: HeadProps) {
  return props.isWeek ? <WeekHead {...props} /> : <DayHead {...props} />;
}

function Hours({
  span,
  hourPx,
  language,
  now,
}: {
  readonly span: Span;
  readonly hourPx: number;
  readonly language: string;
  readonly now: { readonly top: number; readonly visible: boolean };
}) {
  const count = (span.to - span.from) / 60;
  const first = span.from / 60;
  return (
    <div className={style['hours']} data-hours="" aria-hidden="true">
      {Array.from({ length: count }, (_, index) => {
        const hour = (first + index) % 24;
        const top = index * hourPx;
        return (
          <span key={String(top)} className={style['hour']} style={{ top }}>
            {hourText(hour, language)}
          </span>
        );
      })}
      {now.visible && <span className={style['nowDot']} style={{ top: now.top }} />}
    </div>
  );
}

interface BodyInput {
  readonly props: TimeGridProps;
  readonly look: Look;
  readonly placed: readonly PlacedColumn[];
  readonly columns: readonly Column[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly showRoom: boolean;
  readonly template: string;
  readonly bodyHeight: number;
  readonly gradient: string;
  readonly tabIndexFor: (id: string) => 0 | -1;
  readonly now: { readonly top: number; readonly visible: boolean };
  readonly factsOf: (session: Session, showRoom?: boolean) => BoxFacts;
}

function GridBody(input: BodyInput) {
  const { props, look, placed, showRoom, tabIndexFor, now, factsOf } = input;
  const active = props.place.session;
  const isDay = props.view === 'day';
  const canPlan = props.planning.canPlan;
  return (
    <div
      className={style['columns']}
      style={{
        gridColumn: '2 / -1',
        gridRow: 2,
        gridTemplateColumns: input.template,
        height: input.bodyHeight,
        backgroundImage: input.gradient,
      }}
    >
      {placed.map((one) => (
        <div
          key={one.column.id}
          role="group"
          aria-label={labelOf(one.column, look)}
          data-column={one.column.id}
          className={`${style['column']} ${canPlan ? style['planning'] : ''}`}
        >
          {one.items.map((item) => (
            <HeldBox
              key={item.session.session_id}
              store={props.moving.store}
              session={item.session}
              facts={factsOf(item.session, showRoom)}
              isOpen={active === item.session.session_id}
              onOpen={props.onOpen}
              reach={props.moving.reachOf(item.session)}
              layout={item.height < SHORT ? 'line' : 'box'}
              tabIndex={tabIndexFor(item.session.session_id)}
              style={{
                position: 'absolute',
                top: item.top,
                height: item.height,
                left: `${String(item.left)}%`,
                width: `${String(item.width)}%`,
              }}
            />
          ))}
          {!isDay && now.visible && one.column.day === props.today && (
            <div className={style['now']} style={{ top: now.top }} aria-hidden="true" />
          )}
        </div>
      ))}
      {isDay && now.visible && (
        <div className={style['now']} style={{ top: now.top }} aria-hidden="true" />
      )}
      <HeldCopy
        moving={props.moving}
        columns={input.columns}
        hours={input.hours}
        hourPx={input.hourPx}
        bodyHeight={input.bodyHeight}
        studio={props.studio}
        staff={look.staff}
        sessions={props.sessions}
      />
      <PlanCopy
        planning={props.planning}
        moving={props.moving}
        columns={input.columns}
        hours={input.hours}
        hourPx={input.hourPx}
        bodyHeight={input.bodyHeight}
        studio={props.studio}
        staff={look.staff}
        sessions={props.sessions}
      />
    </div>
  );
}

function nowOf(input: {
  readonly days: readonly string[];
  readonly today: string;
  readonly clockDay: string;
  readonly minute: number;
  readonly hours: Span;
  readonly hourPx: number;
}): { readonly top: number; readonly visible: boolean } {
  const { days, today, clockDay, minute, hours, hourPx } = input;
  const visible =
    days.includes(today) && clockDay === today && minute >= hours.from && minute <= hours.to;
  return { visible, top: ((minute - hours.from) / 60) * hourPx };
}

/** The hours of the day, with the sessions in the columns of a week or of a day. */
export function TimeGrid(props: TimeGridProps) {
  const messages = useMessages();
  const language = useLanguage();
  const isNarrow = useIsNarrow();
  const coarse = useMedia('(pointer: coarse)');
  const nowAt = useNowAt();
  const { now } = usePlatform();
  const factsOf = useBoxFacts(props.studio);
  const heldHours = useHeldPart(props.moving.store, heldHoursOf);
  const by = props.place.by ?? 'teacher';
  const layout = layoutFor(props, isNarrow);
  const spans = layout.sessions.map(spanOf);
  const extra = spanOfKey(heldHours);
  const hours = hoursShown(extra === undefined ? spans : [...spans, extra]);
  const hourCount = (hours.to - hours.from) / 60;
  const isWeek = props.view === 'week';
  const { gridRef, tabIndexFor } = useGridArrows({ layout, props, nowAt });
  const headRef = useRef<HTMLDivElement>(null);
  const room = useRoom(gridRef, headRef);
  const hourPx = hourHeight(room ?? 0, hourCount);
  const least = leastOf(coarse, hourPx);
  const placed = layout.columns.map((column) =>
    placeColumn({
      column,
      columns: layout.columns,
      sessions: layout.sessions,
      hours,
      hourPx,
      least,
    }),
  );
  const template = templateOf(placed, coarse);
  useScrollToNow({
    box: gridRef,
    studioId: props.studio.studio_id,
    days: props.days,
    span: hours,
    hourPx,
    today: props.today,
    timeZone: props.studio.time_zone,
    now,
    isReady: !props.isBusy && room !== null,
  });
  usePointer({
    box: gridRef,
    moving: props.moving,
    planning: props.planning,
    isMonth: false,
    facts: {
      sessions: props.sessions,
      columns: layout.columns,
      days: props.days,
      hourPx,
      span: hours,
    },
  });
  const clock = onClock(props.studio.time_zone, nowAt);
  const nowState = nowOf({
    days: props.days,
    today: props.today,
    clockDay: clock.day,
    minute: minutesOf(clock.time),
    hours,
    hourPx,
  });
  const look: Look = {
    studio: props.studio,
    staff: props.staff,
    texts: messages.calendarPage,
    language,
  };
  const hasStops = isWeek || layout.sessions.length > 0;
  const label = hasStops ? messages.schedulePage.title : dayText(props.day, language);
  return (
    <div
      ref={gridRef}
      className={style['scroller']}
      data-grid-box=""
      aria-busy={props.isBusy || undefined}
      role="group"
      tabIndex={hasStops ? -1 : 0}
      aria-label={label}
    >
      <div className={style['grid']} style={{ gridTemplateColumns: `var(--hours) ${template}` }}>
        <div ref={headRef} className={style['corner']} />
        {placed.map((one) => (
          <Head
            key={one.column.id}
            column={one.column}
            look={look}
            isWeek={isWeek}
            isToday={one.column.day === props.today}
            tabIndex={tabIndexFor(`head:${one.column.day}`)}
            onDay={props.onDay}
          />
        ))}
        <Hours span={hours} hourPx={hourPx} language={language} now={nowState} />
        <GridBody
          props={props}
          look={look}
          placed={placed}
          columns={layout.columns}
          hours={hours}
          hourPx={hourPx}
          showRoom={showRoomOf(props.view, isNarrow, by)}
          template={template}
          bodyHeight={hourCount * hourPx}
          gradient={`repeating-linear-gradient(to bottom, var(--line) 0, var(--line) 1px, transparent 1px, transparent ${String(hourPx)}px)`}
          tabIndexFor={tabIndexFor}
          now={nowState}
          factsOf={factsOf}
        />
      </div>
    </div>
  );
}
