import { useIsNarrow } from '../../parts/narrow.ts';
import { usePlatform } from '../../platform/platform.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { dayText } from '../../domain/days.ts';
import { monthOf } from '../../domain/months.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import type { Stop } from '../../domain/arrows.ts';
import { type BoxFacts, isSessionOver, useBoxFacts } from './box-facts.tsx';
import { byTime, type Session, type StaffLine, shownSessions } from './columns.ts';
import { dayNumber, weekdayShort } from './grid-text.ts';
import { MonthHeldCopy } from './held-copy.tsx';
import type { CalendarPlace } from './place.ts';
import { teachersOf } from './place.ts';
import { HeldBox } from './session-box.tsx';
import { toneStyle } from './tone.ts';
import { useArrows } from './use-arrows.ts';
import type { Moving } from './use-moving.ts';
import { liftWithSpace } from './use-moving.ts';
import { usePointer } from './use-pointer.ts';
import style from './month-grid.module.css';

interface MonthGridProps {
  readonly studio: Studio;
  readonly place: CalendarPlace;
  readonly day: string;
  readonly days: readonly string[];
  readonly sessions: readonly Session[];
  readonly staff: readonly StaffLine[];
  readonly today: string;
  readonly isBusy: boolean;
  readonly moving: Moving;
  readonly onOpen: (id: string) => void;
  readonly onDay: (day: string) => void;
}

const FEW = 4;
const DOTS = 12;

const dotColor = (session: Session, staff: readonly StaffLine[]): string | undefined => {
  const id = session.plan.instructor_id;
  return id === null
    ? undefined
    : teacherColor(
        id,
        staff.map((one) => one.person_id),
      );
};

function sessionsOn(sessions: readonly Session[], day: string): readonly Session[] {
  return sessions.filter((one) => one.when.day === day).sort(byTime);
}

function monthStops(
  days: readonly string[],
  sessions: readonly Session[],
  isNarrow: boolean,
): readonly Stop[] {
  const stops: Stop[] = [];
  days.forEach((day, column) => {
    stops.push({ id: `head:${day}`, column, at: 0, isHead: true });
    if (isNarrow) {
      return;
    }
    const own = sessionsOn(sessions, day);
    own.slice(0, FEW).forEach((one, at) => {
      stops.push({ id: one.session_id, column, at: at + 1, isHead: false });
    });
    if (own.length > FEW) {
      stops.push({ id: `more:${day}`, column, at: 100, isHead: false });
    }
  });
  return stops;
}

interface CellProps {
  readonly day: string;
  readonly current: string;
  readonly label: string;
  readonly own: readonly Session[];
  readonly today: string;
  readonly isOpen: string | undefined;
  readonly onOpen: (id: string) => void;
  readonly onDay: (day: string) => void;
  readonly staff: readonly StaffLine[];
  readonly factsOf: (session: Session) => BoxFacts;
  readonly tabIndex: (id: string) => 0 | -1;
  readonly texts: ReturnType<typeof useMessages>['calendarPage'];
  readonly language: string;
  readonly moving: Moving;
}

function WideCell(input: CellProps) {
  const { day, current, label, own, today, texts, moving } = input;
  const other = monthOf(day) !== monthOf(current);
  const isToday = day === today;
  const said = `${label}, ${texts.sessions(own.length)}`;
  const rest = own.length - FEW;
  return (
    <div className={`${style['cell']} ${other ? style['other'] : ''}`} data-day={day}>
      <button
        type="button"
        className={`${style['number']} ${isToday ? style['today'] : ''}`}
        aria-label={said}
        aria-current={isToday ? 'date' : undefined}
        data-stop={`head:${day}`}
        tabIndex={input.tabIndex(`head:${day}`)}
        onClick={() => {
          input.onDay(day);
        }}
      >
        {dayNumber(day, input.language)}
      </button>
      {own.slice(0, FEW).map((session) => (
        <HeldBox
          key={session.session_id}
          store={moving.store}
          session={session}
          facts={input.factsOf(session)}
          isOpen={input.isOpen === session.session_id}
          onOpen={input.onOpen}
          reach={moving.reachOf(session)}
          layout="line"
          tabIndex={input.tabIndex(session.session_id)}
        />
      ))}
      {rest > 0 && (
        <button
          type="button"
          className={style['more']}
          data-stop={`more:${day}`}
          tabIndex={input.tabIndex(`more:${day}`)}
          onClick={() => {
            input.onDay(day);
          }}
        >
          {texts.more(rest)}
        </button>
      )}
    </div>
  );
}

function NarrowCell(input: CellProps) {
  const { day, current, label, own, today, texts } = input;
  const other = monthOf(day) !== monthOf(current);
  const isToday = day === today;
  const said = `${label}, ${texts.sessions(own.length)}`;
  return (
    <button
      type="button"
      className={`${style['narrowCell']} ${other ? style['other'] : ''}`}
      aria-label={said}
      aria-current={isToday ? 'date' : undefined}
      data-stop={`head:${day}`}
      data-day={day}
      tabIndex={input.tabIndex(`head:${day}`)}
      onClick={() => {
        input.onDay(day);
      }}
    >
      <span className={`${style['numberText']} ${isToday ? style['today'] : ''}`}>
        {dayNumber(day, input.language)}
      </span>
      <span className={style['dots']} aria-hidden="true">
        {own.slice(0, DOTS).map((session) => (
          <span
            key={session.session_id}
            className={style['dot']}
            style={toneStyle(dotColor(session, input.staff))}
          />
        ))}
      </span>
    </button>
  );
}

/** The month, a cell for each day of the weeks that it touches. */
export function MonthGrid(props: MonthGridProps) {
  const messages = useMessages();
  const texts = messages.calendarPage;
  const language = useLanguage();
  const isNarrow = useIsNarrow();
  const { now } = usePlatform();
  const factsOf = useBoxFacts(props.studio);
  const at = now();
  const shown = shownSessions(props.sessions, teachersOf(props.place), props.place.room);
  const stops = monthStops(props.days, shown, isNarrow);
  const overIds = new Set(
    shown.filter((one) => isSessionOver(one, at)).map((one) => one.session_id),
  );
  const { ref: boxRef, tabIndexFor } = useArrows({
    stops,
    below: 7,
    openId: props.place.session,
    isOver: (id) => overIds.has(id),
    space: (id) => liftWithSpace(props.moving, props.sessions, id),
  });
  usePointer({
    box: boxRef,
    moving: props.moving,
    isMonth: true,
    facts: {
      sessions: props.sessions,
      columns: [],
      days: props.days,
      hourPx: 0,
      span: { from: 0, to: 1440 },
    },
  });
  const weekdays = props.days.slice(0, 7);
  const Cell = isNarrow ? NarrowCell : WideCell;
  return (
    <div
      ref={boxRef}
      role="group"
      aria-label={messages.schedulePage.title}
      className={style['box']}
      data-grid-box=""
      tabIndex={-1}
      aria-busy={props.isBusy || undefined}
    >
      <div className={style['grid']}>
        {weekdays.map((day) => (
          <div key={day} className={style['weekday']}>
            {weekdayShort(day, language)}
          </div>
        ))}
        {props.days.map((day) => (
          <Cell
            key={day}
            day={day}
            current={props.day}
            label={dayText(day, language)}
            own={sessionsOn(shown, day)}
            today={props.today}
            factsOf={factsOf}
            isOpen={props.place.session}
            staff={props.staff}
            onOpen={props.onOpen}
            onDay={props.onDay}
            language={language}
            tabIndex={tabIndexFor}
            texts={texts}
            moving={props.moving}
          />
        ))}
        <MonthHeldCopy
          moving={props.moving}
          days={props.days}
          studio={props.studio}
          staff={props.staff}
          sessions={props.sessions}
        />
      </div>
    </div>
  );
}
