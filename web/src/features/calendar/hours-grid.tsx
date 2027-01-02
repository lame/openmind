import { type RefObject, type ReactNode, useRef } from 'react';
import type { Stop } from '../../domain/arrows.ts';
import { drawnSpan, minutesOf } from '../../domain/day-grid.ts';
import { dayText, placeInWeek } from '../../domain/days.ts';
import { freeOn, type FreeBlock, takenOutOn } from '../../domain/free-hours.ts';
import { clockAt } from '../../domain/moving.ts';
import type { OpenLine } from '../../domain/open-hours.ts';
import { clockShort, monthDayText, spanText } from '../../domain/short-times.ts';
import type { Span } from '../../domain/side-by-side.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useOffer } from '../../parts/company.ts';
import { useMedia } from '../../parts/narrow.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS } from '../../parts/plan-fields.tsx';
import { useOfficeOptions } from '../../parts/staff.ts';
import type { Column, Session, StaffLine } from './columns.ts';
import { type GridGeometry, GridFrame } from './grid-frame.tsx';
import { clampedPlace, CopyBox, heldKey, useScrollOnKeys } from './held-copy.tsx';
import type { Lifted } from './held.ts';
import { type Store, useHeldPart } from './held.ts';
import type { PlanMark } from './plan-values.ts';
import { leastOf, placeColumn } from './time-grid.tsx';
import { toneStyle } from './tone.ts';
import { blockStopId, type HoursMoving, reachOfBlock } from './use-hours.ts';
import type { Planner } from './use-pointer.ts';
import heldStyle from './held-copy.module.css';
import style from './hours-grid.module.css';
import notFreeStyle from './not-free.module.css';

/** What the hours grid knows of the place that is being added. */
export interface HoursPlanning extends Planner {
  readonly mark: Store<PlanMark | undefined>;
  readonly pull: Store<PlanMark | undefined>;
}

interface HoursGridProps {
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly personId: string;
  readonly lines: readonly OpenLine[];
  readonly sessions: readonly Session[];
  readonly days: readonly string[];
  readonly today: string;
  readonly isBusy: boolean;
  readonly moving: HoursMoving;
  readonly planning: HoursPlanning;
  readonly openId: string | undefined;
  readonly onOpen: (block: FreeBlock) => void;
}

export const dayColumns = (days: readonly string[]): readonly Column[] =>
  days.map((day) => ({ id: `day:${day}`, day, kind: 'day' }));

const spanOfSession = (session: Session): Span => {
  const from = minutesOf(session.when.time);
  return { from, to: from + session.plan.minutes };
};

const spanTextOf = (from: number, to: number, language: string): string =>
  spanText(clockAt(from), to - from, language);

function countsWords(
  block: FreeBlock,
  texts: Messages['calendarPage'],
  messages: Messages,
  language: string,
): string {
  if (block.counts === 'every') {
    const day = DAYS[placeInWeek(block.day)];
    return day === undefined ? '' : messages.bookingPage.every[day];
  }
  return texts.hours.only(monthDayText(block.day, language));
}

function blockLabel(input: {
  readonly block: FreeBlock;
  readonly texts: Messages['calendarPage'];
  readonly messages: Messages;
  readonly language: string;
}): string {
  const { block, texts, messages, language } = input;
  return [
    `${texts.hours.free} ${spanTextOf(block.from, block.to, language)}`,
    dayText(block.day, language),
    countsWords(block, texts, messages, language),
  ].join(', ');
}

const wholeHours = (spot: { readonly start: number; readonly minutes: number }): string => {
  const from = Math.floor(spot.start / 60) * 60;
  const to = Math.min(1440, Math.ceil((spot.start + spot.minutes) / 60) * 60);
  return `${from} ${to}`;
};

const heldHoursOf = (held: Lifted | undefined): string =>
  held?.by === 'keys' ? wholeHours(held.to) : '';

const spanOfKey = (text: string): Span | undefined => {
  if (text === '') {
    return undefined;
  }
  const [from = '', to = ''] = text.split(' ');
  return { from: Number(from), to: Number(to) };
};

interface CopyProps {
  readonly moving: HoursMoving;
  readonly planning: HoursPlanning;
  readonly columns: readonly Column[];
  readonly personId: string;
  readonly staff: readonly StaffLine[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
}

interface CopyAtProps {
  readonly spot: { readonly day: string; readonly start: number; readonly minutes: number };
  readonly columns: readonly Column[];
  readonly tone: ReturnType<typeof toneStyle>;
  readonly hours: Span;
  readonly hourPx: number;
  readonly bodyHeight: number;
  readonly isPlanned: boolean;
  readonly language: string;
  readonly label?: string | undefined;
  readonly boxRef?: RefObject<HTMLDivElement | null> | undefined;
}

function CopyAt(input: CopyAtProps) {
  const { spot, columns, tone, hours, hourPx, bodyHeight, isPlanned, language, label } = input;
  const { boxRef } = input;
  const index = columns.findIndex((column) => column.day === spot.day);
  if (index === -1) {
    return null;
  }
  const wordsSpot = {
    day: spot.day,
    start: spot.start,
    minutes: spot.minutes,
    who: null,
    room: null,
  };
  const place = clampedPlace({ spot: wordsSpot, hours, hourPx, bodyHeight });
  return (
    <CopyBox
      ref={boxRef}
      place={{ column: index, columns: columns.length, ...place }}
      tone={tone}
      label={label}
      isPlanned={isPlanned}
      words={
        <span className={heldStyle['words']}>
          <strong>{spanTextOf(spot.start, spot.start + spot.minutes, language)}</strong>
        </span>
      }
    />
  );
}

function HoursCopy(props: CopyProps) {
  const { moving, planning, columns, personId, staff, hours, hourPx, bodyHeight } = props;
  const language = useLanguage();
  const messages = useMessages();
  const held = useHeldPart(moving.store, (one) => one);
  const mark = useHeldPart(planning.mark, (one) => one);
  const pull = useHeldPart(planning.pull, (one) => one);
  const ref = useRef<HTMLDivElement>(null);
  useScrollOnKeys(ref, moving, heldKey(held));
  const shown = pull ?? mark;
  const color = teacherColor(
    personId,
    staff.map((one) => one.person_id),
  );
  const shared = { columns, tone: toneStyle(color), hours, hourPx, bodyHeight, language };
  return (
    <>
      {held !== undefined && (
        <CopyAt
          spot={{ day: held.to.day, start: held.to.start, minutes: held.to.minutes }}
          {...shared}
          boxRef={ref}
          label={held.clash === undefined ? undefined : messages.calendarPage.moving.past}
          isPlanned={false}
        />
      )}
      {shown !== undefined && (
        <CopyAt
          spot={{
            day: shown.spot.day,
            start: shown.spot.start,
            minutes: shown.spot.minutes,
          }}
          {...shared}
          isPlanned
        />
      )}
    </>
  );
}

interface ColumnProps {
  readonly column: Column;
  readonly columns: readonly Column[];
  readonly today: string;
  readonly lines: readonly OpenLine[];
  readonly blocks: readonly FreeBlock[];
  readonly sessions: readonly Session[];
  readonly openId: string | undefined;
  readonly geometry: GridGeometry;
  readonly coarse: boolean;
  readonly language: string;
  readonly texts: Messages['calendarPage'];
  readonly messages: Messages;
  readonly color: string | undefined;
  readonly onOpen: (block: FreeBlock) => void;
  readonly nameOf: (session: Session) => string;
}

function TakenOut(props: {
  readonly spans: readonly Span[];
  readonly hours: Span;
  readonly hourPx: number;
  readonly language: string;
  readonly label: string;
}) {
  const { spans, hours, hourPx, language, label } = props;
  return (
    <>
      {spans.map((span) => {
        const top = ((span.from - hours.from) / 60) * hourPx;
        const height = ((span.to - span.from) / 60) * hourPx;
        const isTall = span.to - span.from >= 60;
        return (
          <div
            key={`${String(span.from)}:${String(span.to)}`}
            className={notFreeStyle['band']}
            data-taken-out=""
            style={{ top, height }}
          >
            <span className={style['takenLabel']}>
              {label}
              <span className={isTall ? undefined : style['takenTimeHidden']}>
                {` ${spanTextOf(span.from, span.to, language)}`}
              </span>
            </span>
          </div>
        );
      })}
    </>
  );
}

function HoursColumn(props: ColumnProps) {
  const { column, columns, blocks, sessions, geometry, language } = props;
  const own = sessions.filter((one) => one.when.day === column.day);
  const least = leastOf(props.coarse, geometry.hourPx);
  const placed = placeColumn({
    column,
    columns,
    sessions,
    hours: geometry.hours,
    hourPx: geometry.hourPx,
    least,
  });
  const leftWidth = own.length > 0 ? '58%' : '100%';
  const takenOut = takenOutOn(props.lines, column.day, geometry.hours);
  return (
    <>
      <TakenOut
        spans={takenOut}
        hours={geometry.hours}
        hourPx={geometry.hourPx}
        language={language}
        label={props.messages.rulesPage.notFree}
      />
      {blocks.map((block) => {
        const span = drawnSpan({ from: block.from, to: block.to }, least);
        const start = ((span.from - geometry.hours.from) / 60) * geometry.hourPx;
        const height = ((span.to - span.from) / 60) * geometry.hourPx;
        const id = blockStopId(block.day, block.from);
        const reach = reachOfBlock(block, props.today);
        const isOpen = props.openId === id;
        const classes = [
          style['block'],
          block.counts === 'only' ? style['only'] : undefined,
          isOpen ? style['open'] : undefined,
        ]
          .filter((one) => one !== undefined)
          .join(' ');
        return (
          <button
            key={id}
            type="button"
            className={classes}
            style={{
              ...toneStyle(props.color),
              top: start,
              height,
              left: 0,
              width: leftWidth,
            }}
            data-stop={id}
            data-reach={reach === 'none' ? undefined : reach}
            aria-label={blockLabel({
              block,
              texts: props.texts,
              messages: props.messages,
              language,
            })}
            aria-current={isOpen ? 'true' : undefined}
            tabIndex={geometry.tabIndexFor(id)}
            onClick={() => {
              props.onOpen(block);
            }}
          >
            <strong>{props.texts.hours.free}</strong>{' '}
            <span>{spanTextOf(block.from, block.to, language)}</span>
          </button>
        );
      })}
      {placed.items.map((item) => (
        <div
          key={item.session.session_id}
          className={style['session']}
          style={{
            ...toneStyle(props.color),
            top: item.top,
            height: item.height,
            left: own.length > 0 ? `${58 + item.left * 0.42}%` : 0,
            width: own.length > 0 ? `${item.width * 0.42}%` : '100%',
          }}
        >
          <strong>{clockShort(item.session.when.time, language)}</strong>{' '}
          <span>{props.nameOf(item.session)}</span>
        </div>
      ))}
    </>
  );
}

/** The free hours of one teacher in the days of the week, with their sessions beside them. */
export function HoursGrid(props: HoursGridProps) {
  const messages = useMessages();
  const language = useLanguage();
  const texts = messages.calendarPage;
  const coarse = useMedia('(pointer: coarse)');
  const { nameOf } = useOffer();
  const { nameOf: nameOfOption } = useOfficeOptions();
  const columns = dayColumns(props.days);
  const teacherSessions = props.sessions.filter(
    (one) =>
      one.plan.instructor_id === props.personId &&
      one.state !== 'cancelled' &&
      props.days.includes(one.when.day),
  );
  const blocksByDay = props.days.map((day) => freeOn(props.lines, day));
  const blocks = blocksByDay.flat();
  const stops: Stop[] = blocksByDay.flatMap((own, column) =>
    own.map((block) => ({
      id: blockStopId(block.day, block.from),
      column,
      at: block.from,
      isHead: false,
    })),
  );
  const heldHours = useHeldPart(props.moving.store, heldHoursOf);
  const extra = spanOfKey(heldHours);
  const spans: Span[] = [
    ...blocks.map((block) => ({ from: block.from, to: block.to })),
    ...teacherSessions.map(spanOfSession),
    ...(extra === undefined ? [] : [extra]),
  ];
  const overIds = new Set(
    blocks
      .filter((block) => block.counts === 'only' && block.day < props.today)
      .map((block) => blockStopId(block.day, block.from)),
  );
  const color = teacherColor(
    props.personId,
    props.staff.map((one) => one.person_id),
  );
  const sessionName = (session: Session): string =>
    nameOfOption(session.appointment_option_id) ?? nameOf(session.service_id);
  const renderColumn = (column: Column, geometry: GridGeometry): ReactNode => (
    <HoursColumn
      column={column}
      columns={columns}
      today={props.today}
      lines={props.lines}
      blocks={blocksByDay[props.days.indexOf(column.day)] ?? []}
      sessions={teacherSessions}
      openId={props.openId}
      geometry={geometry}
      coarse={coarse}
      language={language}
      texts={texts}
      messages={messages}
      color={color}
      onOpen={props.onOpen}
      nameOf={sessionName}
    />
  );
  const overlay = (geometry: GridGeometry): ReactNode => (
    <HoursCopy
      moving={props.moving}
      planning={props.planning}
      columns={columns}
      personId={props.personId}
      staff={props.staff}
      hours={geometry.hours}
      hourPx={geometry.hourPx}
      bodyHeight={geometry.bodyHeight}
    />
  );
  return (
    <GridFrame
      columns={columns}
      spans={spans}
      isWeek
      plainHeads
      today={props.today}
      days={props.days}
      studio={props.studio}
      staff={props.staff}
      isBusy={props.isBusy}
      onDay={() => undefined}
      stops={stops}
      openId={props.openId}
      isOver={(id) => overIds.has(id)}
      canPlan={props.planning.canPlan}
      moving={props.moving}
      planner={props.planning}
      label={texts.hours.title}
      leastWidthOf={() => (columns.length > 3 ? '6rem' : '0px')}
      renderColumn={renderColumn}
      overlay={overlay}
    />
  );
}
