import {
  type ReactNode,
  type RefObject,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import type { Stop } from '../../domain/arrows.ts';
import { hourHeight, hoursShown, minutesOf } from '../../domain/day-grid.ts';
import { dayText, onClock } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import type { Span } from '../../domain/side-by-side.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { shortNameOf } from './box-facts.tsx';
import type { Column, StaffLine } from './columns.ts';
import { dayNumber, hourText, weekdayShort } from './grid-text.ts';
import type { Mover } from './mover.ts';
import { toneStyle } from './tone.ts';
import { useArrows } from './use-arrows.ts';
import type { Planner } from './use-pointer.ts';
import { usePointer } from './use-pointer.ts';
import style from './time-grid.module.css';

/** What the contents of the columns and the copies know of the grid once it is measured. */
export interface GridGeometry {
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
  readonly tabIndexFor: (id: string) => 0 | -1;
}

interface GridFrameProps {
  readonly columns: readonly Column[];
  readonly spans: readonly Span[];
  readonly isWeek: boolean;
  readonly plainHeads?: boolean | undefined;
  readonly today: string;
  readonly days: readonly string[];
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly isBusy: boolean;
  readonly onDay: (day: string) => void;
  readonly stops: readonly Stop[];
  readonly openId?: string | undefined;
  readonly isOver?: ((id: string) => boolean) | undefined;
  readonly canPlan: boolean;
  readonly moving: Mover;
  readonly planner?: Planner | undefined;
  readonly label: string;
  readonly leastWidthOf: (column: Column, geometry: GridGeometry) => string;
  readonly renderColumn: (column: Column, geometry: GridGeometry) => ReactNode;
  readonly overlay: (geometry: GridGeometry) => ReactNode;
}

interface Look {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly texts: Messages['calendarPage'];
  readonly language: string;
}

interface Now {
  readonly top: number;
  readonly visible: boolean;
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

function PlainWeekHead({ column, look, isToday }: Pick<HeadProps, 'column' | 'look' | 'isToday'>) {
  const short = weekdayShort(column.day, look.language);
  const number = dayNumber(column.day, look.language);
  return (
    <div
      className={`${style['head']} ${isToday ? style['today'] : ''}`}
      aria-current={isToday ? 'date' : undefined}
    >
      <span>{short}</span> <span>{number}</span>
    </div>
  );
}

function Head(props: HeadProps & { readonly plain?: boolean | undefined }) {
  if (props.plain === true) {
    return <PlainWeekHead column={props.column} look={props.look} isToday={props.isToday} />;
  }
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
  readonly now: Now;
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

export function useNowAt(): Date {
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

function nowOf(input: {
  readonly days: readonly string[];
  readonly today: string;
  readonly clockDay: string;
  readonly minute: number;
  readonly hours: Span;
  readonly hourPx: number;
}): Now {
  const { days, today, clockDay, minute, hours, hourPx } = input;
  const visible =
    days.includes(today) && clockDay === today && minute >= hours.from && minute <= hours.to;
  return { visible, top: ((minute - hours.from) / 60) * hourPx };
}

const templateOf = (
  columns: readonly Column[],
  leastWidthOf: (column: Column, geometry: GridGeometry) => string,
  geometry: GridGeometry,
): string => {
  const template = columns
    .map((column) => `minmax(${leastWidthOf(column, geometry)}, 1fr)`)
    .join(' ');
  return template === '' ? 'minmax(0, 1fr)' : template;
};

interface ColumnsProps {
  readonly columns: readonly Column[];
  readonly look: Look;
  readonly canPlan: boolean;
  readonly isWeek: boolean;
  readonly today: string;
  readonly now: Now;
  readonly geometry: GridGeometry;
  readonly template: string;
  readonly renderColumn: (column: Column, geometry: GridGeometry) => ReactNode;
  readonly overlay: (geometry: GridGeometry) => ReactNode;
}

function ColumnsOf(input: ColumnsProps) {
  const { columns, look, canPlan, isWeek, today, now, geometry, template } = input;
  const gradient = `repeating-linear-gradient(to bottom, var(--line) 0, var(--line) 1px, transparent 1px, transparent ${String(geometry.hourPx)}px)`;
  return (
    <div
      className={style['columns']}
      style={{
        gridColumn: '2 / -1',
        gridRow: 2,
        gridTemplateColumns: template,
        height: geometry.bodyHeight,
        backgroundImage: gradient,
      }}
    >
      {columns.map((column) => (
        <div
          key={column.id}
          role="group"
          aria-label={labelOf(column, look)}
          data-column={column.id}
          className={`${style['column']} ${canPlan ? style['planning'] : ''}`}
        >
          {input.renderColumn(column, geometry)}
          {isWeek && now.visible && column.day === today && (
            <div className={style['now']} style={{ top: now.top }} aria-hidden="true" />
          )}
        </div>
      ))}
      {!isWeek && now.visible && (
        <div className={style['now']} style={{ top: now.top }} aria-hidden="true" />
      )}
      {input.overlay(geometry)}
    </div>
  );
}

/** The frame of the hours of a day or a week, whatever stands in its columns. */
export function GridFrame(props: GridFrameProps) {
  const { columns, spans, isWeek, plainHeads, today, days, studio, staff, isBusy, onDay } = props;
  const { stops, openId, isOver, canPlan, moving, planner, label } = props;
  const messages = useMessages();
  const language = useLanguage();
  const nowAt = useNowAt();
  const { now } = usePlatform();
  const look: Look = {
    studio,
    staff,
    texts: messages.calendarPage,
    language,
  };
  const { ref: gridRef, tabIndexFor } = useArrows({
    stops,
    openId,
    isOver,
    space: (id) => moving.liftAt(id, 'keys'),
  });
  const headRef = useRef<HTMLDivElement>(null);
  const room = useRoom(gridRef, headRef);
  const hours = hoursShown(spans);
  const hourCount = (hours.to - hours.from) / 60;
  const hourPx = hourHeight(room ?? 0, hourCount);
  const geometry: GridGeometry = {
    hours,
    hourPx,
    bodyHeight: hourCount * hourPx,
    tabIndexFor,
  };
  const template = templateOf(columns, props.leastWidthOf, geometry);
  useScrollToNow({
    box: gridRef,
    studioId: studio.studio_id,
    days,
    span: hours,
    hourPx,
    today,
    timeZone: studio.time_zone,
    now,
    isReady: !isBusy && room !== null,
  });
  usePointer({
    box: gridRef,
    moving,
    planner,
    isMonth: false,
    facts: { columns, days, hourPx, span: hours },
  });
  const clock = onClock(studio.time_zone, nowAt);
  const nowState = nowOf({
    days,
    today,
    clockDay: clock.day,
    minute: minutesOf(clock.time),
    hours,
    hourPx,
  });
  const hasStops = stops.length > 0;
  return (
    <div
      ref={gridRef}
      className={style['scroller']}
      data-grid-box=""
      aria-busy={isBusy || undefined}
      role="group"
      tabIndex={hasStops ? -1 : 0}
      aria-label={label}
    >
      <div className={style['grid']} style={{ gridTemplateColumns: `var(--hours) ${template}` }}>
        <div ref={headRef} className={style['corner']} />
        {columns.map((column) => (
          <Head
            key={column.id}
            column={column}
            look={look}
            isWeek={isWeek}
            plain={plainHeads}
            isToday={column.day === today}
            tabIndex={tabIndexFor(`head:${column.day}`)}
            onDay={onDay}
          />
        ))}
        <Hours span={hours} hourPx={hourPx} language={language} now={nowState} />
        <ColumnsOf
          columns={columns}
          look={look}
          canPlan={canPlan}
          isWeek={isWeek}
          today={today}
          now={nowState}
          geometry={geometry}
          template={template}
          renderColumn={props.renderColumn}
          overlay={props.overlay}
        />
      </div>
    </div>
  );
}
