import { useEffect, useId, useRef, useState } from 'react';
import type { Outcome, Schemas } from '../../api/client.ts';
import { useReadIf } from '../../api/hooks.ts';
import { daysApart } from '../../domain/series-shift.ts';
import { weekdayText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { isOpenThen, type OpenLine } from '../../domain/open-hours.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { DAYS } from '../../parts/plan-fields.tsx';
import { Button, Dialog, Row } from '../../ui/page.tsx';
import type { Session, StaffLine } from './columns.ts';
import { type Held, useHeldPart } from './held.ts';
import {
  type ClashLook,
  placeWords,
  sessionName,
  teacherName,
  useClashLook,
} from './moving-text.ts';
import { type SeriesWay, seriesWay, shiftedRepeatDays } from './send-move.ts';
import type { Moving } from './use-moving.ts';
import style from './move-question.module.css';

interface QuestionProps {
  readonly moving: Moving;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
  readonly today: string;
}

type MovingTexts = Messages['calendarPage']['moving'];

function reasonFor(way: SeriesWay, texts: MovingTexts): string | undefined {
  switch (way) {
    case 'today':
      return texts.becauseToday;
    case 'changed':
      return texts.becauseChanged;
    case 'far':
      return texts.becauseFar;
    case 'none':
    case 'open':
      return undefined;
  }
}

function allAfterLabel(
  way: SeriesWay,
  reach: Schemas['SeriesReach'] | undefined,
  texts: Messages['calendarPage'],
): string {
  const moving = texts.moving;
  if (way !== 'open') {
    const reason = reasonFor(way, moving);
    return reason === undefined ? moving.allAfter : `${moving.allAfter} ${reason}`;
  }
  if (reach === undefined) {
    return moving.allAfter;
  }
  const counts = [texts.sessions(reach.sessions)];
  if (reach.bookings > 0) {
    counts.push(moving.bookings(reach.bookings));
  }
  return `${moving.allAfter}, ${counts.join(', ')}`;
}

function reachCounts(reach: Schemas['SeriesReach'] | undefined): {
  readonly booked: number;
  readonly waiting: number;
} {
  if (reach === undefined) {
    return { booked: 0, waiting: 0 };
  }
  return { booked: reach.bookings, waiting: reach.waiting };
}

function peopleWords(
  held: Held,
  isWhole: boolean,
  reach: Schemas['SeriesReach'] | undefined,
  texts: Messages['calendarPage'],
): string | undefined {
  const moving = texts.moving;
  const { session } = held;
  if (session.appointment_option_id != null) {
    if (session.client == null) {
      return undefined;
    }
    const name = fullName(session.client);
    return session.clients_are_told ? moving.clientKeepsAndEmail(name) : moving.clientKeeps(name);
  }
  const counts = isWhole
    ? reachCounts(reach)
    : { booked: session.booked, waiting: session.waiting };
  const parts: string[] = [];
  if (counts.booked > 0) {
    parts.push(isWhole ? moving.bookings(counts.booked) : moving.peopleBooked(counts.booked));
  }
  if (counts.waiting > 0) {
    parts.push(moving.peopleWaiting(counts.waiting));
  }
  if (parts.length === 0) {
    return undefined;
  }
  const tail = session.clients_are_told ? moving.keepsPlaceAndEmail : moving.keepsPlace;
  return `${parts.join(', ')}. ${tail}`;
}

const openLine = (hour: Schemas['OpenHours']): OpenLine => {
  const { on } = hour;
  return {
    from: hour.from,
    until: hour.until,
    open: hour.open,
    on:
      on.type === 'every'
        ? { type: 'every', weekday: DAYS.indexOf(on.weekday) }
        : { type: 'only', day: on.day },
  };
};

function outsideLine(
  held: Held,
  outcome: Outcome<Schemas['BookableHours']> | undefined,
  staff: readonly StaffLine[],
  texts: Messages['calendarPage']['moving'],
): string | undefined {
  if (outcome?.type !== 'ok' || held.session.appointment_option_id == null) {
    return undefined;
  }
  const open = isOpenThen(outcome.value.hours.map(openLine), {
    day: held.to.day,
    start: held.to.start,
    minutes: held.to.minutes,
  });
  if (open) {
    return undefined;
  }
  const teacher = teacherName(held.to.who, staff);
  return teacher === undefined ? undefined : texts.outsideHours(teacher);
}

function weekdayNames(days: readonly Schemas['Day'][], language: string): string {
  const sorted = [...days].sort((a, b) => DAYS.indexOf(a) - DAYS.indexOf(b));
  const names = sorted.map((day) => weekdayText(DAYS.indexOf(day) + 1, language));
  return new Intl.ListFormat(language, { type: 'conjunction' }).format(names);
}

const capitalized = (text: string): string =>
  text === '' ? text : `${text.charAt(0).toUpperCase()}${text.slice(1)}`;

type Series = Schemas['SeriesInfo'];

function seriesOf(
  outcome: Outcome<Schemas['SeriesList']> | undefined,
  seriesId: string | null | undefined,
): Series | undefined {
  if (outcome?.type !== 'ok' || seriesId == null) {
    return undefined;
  }
  return outcome.value.items.find((one) => one.series_id === seriesId);
}

function reachOf(
  outcome: Outcome<Schemas['SeriesReach']> | undefined,
): Schemas['SeriesReach'] | undefined {
  return outcome?.type === 'ok' ? outcome.value : undefined;
}

function daysChangeLine(input: {
  readonly held: Held;
  readonly isWhole: boolean;
  readonly series: Series | undefined;
  readonly language: string;
  readonly texts: Messages['calendarPage']['moving'];
}): string | undefined {
  const { held, isWhole, series, language, texts } = input;
  if (!isWhole || series === undefined || series.repeats.days.length <= 1) {
    return undefined;
  }
  const shift = daysApart(held.from.day, held.to.day);
  if (shift === 0) {
    return undefined;
  }
  const before = capitalized(weekdayNames(series.repeats.days, language));
  const after = weekdayNames(shiftedRepeatDays(series.repeats.days, shift), language);
  return texts.weekdays(before, after);
}

function useSeriesAndWay(input: {
  readonly studio: Studio;
  readonly held: Held;
  readonly today: string;
}): {
  readonly series: Series | undefined;
  readonly way: SeriesWay;
  readonly reach: Schemas['SeriesReach'] | undefined;
} {
  const { studio, held, today } = input;
  const outcome = useReadIf(held.session.series_id != null, '/api/v1/series', {
    studio_id: studio.studio_id,
  });
  const series = seriesOf(outcome.outcome, held.session.series_id);
  const way = seriesWay(held, today, series);
  const reachOutcome = useReadIf(way === 'open', '/api/v1/series/reach', {
    studio_id: studio.studio_id,
    series_id: held.session.series_id ?? '',
    from: held.from.day,
  });
  return { series, way, reach: reachOf(reachOutcome.outcome) };
}

function useOutsideLine(input: {
  readonly studio: Studio;
  readonly held: Held;
  readonly staff: readonly StaffLine[];
  readonly texts: Messages['calendarPage']['moving'];
}): string | undefined {
  const { studio, held, staff, texts } = input;
  const isPrivate = held.session.appointment_option_id != null;
  const outcome = useReadIf(isPrivate && held.to.who !== null, '/api/v1/appointments/hours', {
    studio_id: studio.studio_id,
    person_id: held.to.who ?? '',
  });
  return outsideLine(held, outcome.outcome, staff, texts);
}

interface WaysProps {
  readonly way: SeriesWay;
  readonly reach: Schemas['SeriesReach'] | undefined;
  readonly isWhole: boolean;
  readonly radioName: string;
  readonly texts: Messages['calendarPage'];
  readonly onPick: (choice: 'one' | 'series') => void;
}

function WaysFieldset(input: WaysProps) {
  const { way, reach, isWhole, radioName, texts, onPick } = input;
  if (way === 'none') {
    return null;
  }
  return (
    <fieldset className={style['ways']}>
      <legend>{texts.moving.which}</legend>
      <label className={style['way']}>
        <input
          type="radio"
          name={radioName}
          value="one"
          checked={!isWhole}
          onChange={() => {
            onPick('one');
          }}
        />
        {texts.moving.onlyOne}
      </label>
      <label className={style['way']}>
        <input
          type="radio"
          name={radioName}
          value="series"
          disabled={way !== 'open'}
          checked={isWhole}
          onChange={() => {
            onPick('series');
          }}
        />
        {allAfterLabel(way, reach, texts)}
      </label>
    </fieldset>
  );
}

interface ShownProps extends QuestionProps {
  readonly held: Held;
}

function ShownQuestion(input: ShownProps) {
  const { moving, studio, staff, sessions, today, held } = input;
  const messages = useMessages();
  const language = useLanguage();
  const texts = messages.calendarPage;
  const look: ClashLook = useClashLook({ moving, studio, staff, sessions });
  const radioName = useId();
  const [choice, setChoice] = useState<'one' | 'series'>('one');
  const leaveRef = useRef<HTMLSpanElement>(null);
  const { series, way, reach } = useSeriesAndWay({ studio, held, today });
  const outside = useOutsideLine({ studio, held, staff, texts: texts.moving });
  useEffect(() => {
    const button = leaveRef.current?.querySelector('button');
    if (button instanceof HTMLButtonElement) {
      button.focus();
    }
  }, []);
  const isWhole = choice === 'series' && way === 'open';
  const picked = isWhole ? 'series' : 'one';
  const daysLine = daysChangeLine({ held, isWhole, series, language, texts: texts.moving });
  const name = sessionName(held.session, look);
  const people = peopleWords(held, isWhole, reach, texts);
  const onMove = () => {
    moving.answer({ choice: picked, series, reach });
  };
  return (
    <Dialog
      title={texts.moving.ask(name)}
      onClose={() => {
        moving.leave();
      }}
    >
      <div className={style['places']}>
        <del className={style['old']}>
          <span className={style['said']}>{texts.moving.before}</span>
          {placeWords(held.from, look)}
        </del>
        <ins className={style['new']}>
          <span className={style['said']}>{texts.moving.after}</span>
          {placeWords(held.to, look)}
        </ins>
      </div>
      {people !== undefined && <p className={style['line']}>{people}</p>}
      <WaysFieldset
        way={way}
        reach={reach}
        isWhole={isWhole}
        radioName={radioName}
        texts={texts}
        onPick={setChoice}
      />
      {daysLine !== undefined && <p className={style['line']}>{daysLine}</p>}
      {outside !== undefined && <p className={style['line']}>{outside}</p>}
      <Row>
        <Button onPress={onMove}>{texts.moving.move}</Button>
        <span ref={leaveRef} className={style['leaveBox']}>
          <Button
            quiet
            onPress={() => {
              moving.leave();
            }}
          >
            {texts.moving.leave}
          </Button>
        </span>
      </Row>
    </Dialog>
  );
}

/** Asks before a session is put down where somebody is touched by the change. */
export function MoveQuestion(props: QuestionProps) {
  const held = useHeldPart(props.moving.store, (one) => one);
  if (held?.stage !== 'asked') {
    return null;
  }
  const key = [
    held.session.session_id,
    held.from.day,
    String(held.from.start),
    held.to.day,
    String(held.to.start),
  ].join(':');
  return <ShownQuestion key={key} {...props} held={held} />;
}
