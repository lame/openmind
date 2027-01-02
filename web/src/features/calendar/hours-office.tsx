import { useEffect, useRef, useState } from 'react';
import type { ReadAnswer } from '../../api/client.ts';
import { type Reading, useRead } from '../../api/hooks.ts';
import { clockAt } from '../../domain/moving.ts';
import type { FreeBlock, HoursChange } from '../../domain/free-hours.ts';
import { shortDayText, spanText } from '../../domain/short-times.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useIsNarrow } from '../../parts/narrow.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useStaff } from '../../parts/staff.ts';
import type { HourPerson } from '../../parts/whose-hours.ts';
import { usePlatform } from '../../platform/platform.ts';
import { type Leaving, useLeaving } from '../../ui/side-panel.tsx';
import { shortNameOf } from './box-facts.tsx';
import { focusStop } from './focus-stop.ts';
import { type HoursPlanning, HoursGrid, dayColumns } from './hours-grid.tsx';
import { HoursPanel, type HoursOpen } from './hours-panel.tsx';
import { HoursTools } from './hours-tools.tsx';
import { makeStore, useHeldPart } from './held.ts';
import { MovingBar, MovingRefusal } from './moving-bar.tsx';
import type { Session } from './columns.ts';
import type { CalendarPlace } from './place.ts';
import type { PlanMark } from './plan-values.ts';
import { shownDays } from './shown-days.ts';
import { LineOfDone } from './undo-line.tsx';
import {
  blockStopId,
  type HoursMoving,
  stopAfterChange,
  useHours,
  type WriteResult,
} from './use-hours.ts';
import type { Planner } from './use-pointer.ts';
import style from './calendar-page.module.css';

interface HoursOfficeProps {
  readonly studio: Studio;
  readonly today: string;
  readonly place: CalendarPlace;
  readonly person: HourPerson;
  readonly people: readonly HourPerson[];
  readonly onGo: (place: CalendarPlace) => void;
}

interface ReturnTo {
  readonly element?: HTMLElement | undefined;
  readonly stopId?: string | undefined;
}

const ADD_FROM = 9 * 60;
const ADD_TO = 11 * 60;
const NEW_MINUTES = 120;

interface OpeningActions {
  readonly close: () => void;
  readonly openBlock: (block: FreeBlock) => void;
  readonly openNew: (
    day: string,
    from: number,
    to: number,
    opener: HTMLElement | undefined,
  ) => void;
  readonly openFromPlace: Planner['openFromPlace'];
  readonly finish: (change: HoursChange, result: WriteResult) => void;
  readonly move: () => void;
  readonly leaveWith: (run: () => void) => void;
}

function useOpening(
  hours: HoursMoving,
  leaving: Leaving,
): {
  readonly open: HoursOpen | undefined;
  readonly actions: OpeningActions;
} {
  const [open, setOpen] = useState<HoursOpen | undefined>(undefined);
  const nextKey = useRef(0);
  const returnTo = useRef<ReturnTo | undefined>(undefined);
  const openRef = useRef(open);
  useEffect(() => {
    openRef.current = open;
  }, [open]);
  const showWith = (ret: ReturnTo | undefined, make: (key: number) => HoursOpen): void => {
    const run = (): void => {
      returnTo.current = ret;
      nextKey.current += 1;
      setOpen(make(nextKey.current));
    };
    if (open === undefined) {
      run();
    } else {
      leaving.leave(run);
    }
  };
  const openNew = (
    day: string,
    from: number,
    to: number,
    opener: HTMLElement | undefined,
  ): void => {
    showWith(opener === undefined ? undefined : { element: opener }, (key) => ({
      key,
      kind: 'new',
      day,
      from,
      to,
      opener,
    }));
  };
  useEffect(() => {
    if (open !== undefined) {
      return;
    }
    const at = returnTo.current;
    returnTo.current = undefined;
    if (at === undefined) {
      return;
    }
    if (at.element?.isConnected === true) {
      at.element.focus();
    } else {
      focusStop(at.stopId ?? '');
    }
  }, [open]);
  useEffect(
    () =>
      hours.store.subscribe(() => {
        if (hours.store.get() !== undefined && openRef.current !== undefined) {
          returnTo.current = undefined;
          setOpen(undefined);
        }
      }),
    [hours.store],
  );
  const actions: OpeningActions = {
    close: () => {
      setOpen(undefined);
    },
    openBlock: (block) => {
      if (
        open?.kind === 'block' &&
        open.block.day === block.day &&
        open.block.from === block.from
      ) {
        return;
      }
      const id = blockStopId(block.day, block.from);
      showWith({ stopId: id }, (key) => ({ key, kind: 'block', block, opener: undefined }));
    },
    openNew,
    openFromPlace: (where) => {
      const length = where.minutes ?? NEW_MINUTES;
      openNew(where.day, where.start, Math.min(1440, where.start + length), undefined);
    },
    finish: (change, result) => {
      returnTo.current = undefined;
      setOpen(undefined);
      const target = stopAfterChange(result.lines, change);
      setTimeout(() => {
        focusStop(target);
      }, 0);
    },
    move: () => {
      if (open?.kind !== 'block') {
        return;
      }
      const id = blockStopId(open.block.day, open.block.from);
      returnTo.current = undefined;
      setOpen(undefined);
      hours.liftAt(id, 'keys');
    },
    leaveWith: (run) => {
      if (open === undefined) {
        run();
        return;
      }
      leaving.leave(() => {
        returnTo.current = undefined;
        setOpen(undefined);
        run();
      });
    },
  };
  return { open, actions };
}

function HoursDoneLine({ moving }: { readonly moving: HoursMoving }) {
  const texts = useMessages().calendarPage;
  const done = useHeldPart(moving.done, (one) => one);
  if (done === undefined) {
    return null;
  }
  const words = done.undone ? [texts.moving.putBack] : [done.summary];
  return (
    <LineOfDone
      key={`${String(done.key)}-${done.undone ? 'undone' : 'done'}`}
      words={words}
      label={done.summary}
      isWaiting={false}
      canUndo={!done.undone}
      isUndoing={done.isUndoing}
      undoText={texts.moving.undo}
      onUndo={() => {
        moving.undo();
      }}
      onDismiss={() => {
        moving.dismissDone(done.key);
      }}
      onWaited={() => undefined}
    />
  );
}

function HoursBar(props: {
  readonly moving: HoursMoving;
  readonly columns: ReturnType<typeof dayColumns>;
}) {
  const messages = useMessages();
  const language = useLanguage();
  return (
    <MovingBar
      moving={props.moving}
      columns={props.columns}
      isMonth={false}
      nameOf={() => messages.calendarPage.hours.title}
      partsOf={(held) => [
        shortDayText(held.to.day, language),
        spanText(clockAt(held.to.start), held.to.minutes, language),
      ]}
      clashOf={(held) => (held.clash === undefined ? undefined : messages.calendarPage.moving.past)}
      canLengthen={() => true}
    />
  );
}

function Heard({ moving }: { readonly moving: HoursMoving }) {
  const said = useHeldPart(moving.said, (one) => one);
  return (
    <p role="status" className={style['heard']}>
      {said}
    </p>
  );
}

interface HoursData {
  readonly days: readonly string[];
  readonly day: string;
  readonly isNarrow: boolean;
  readonly allStaff: readonly HourPerson[];
  readonly personId: string;
  readonly name: string;
  readonly leaving: Leaving;
  readonly hours: ReturnType<typeof useHours>;
  readonly sessions: readonly Session[];
  readonly sessionReading: Reading<ReadAnswer<'/api/v1/schedule/office'>>;
  readonly isLoading: boolean;
  readonly timeZone: string;
}

function useHoursData(props: HoursOfficeProps): HoursData {
  const isNarrow = useIsNarrow();
  const { timeZone } = usePlatform();
  const { staff } = useStaff(props.studio.studio_id);
  const days = shownDays('week', props.place.day ?? props.today, isNarrow);
  const day = props.place.day ?? props.today;
  const personId = props.person.person_id;
  const personLine = staff.find((one) => one.person_id === personId) ?? props.person;
  const allStaff = staff.length > 0 ? staff : [personLine];
  const name = shortNameOf(personLine, allStaff);
  const leaving = useLeaving();
  const hours = useHours({
    studio: props.studio,
    personId,
    name,
    days,
    day,
    isNarrow,
    go: (change) => {
      props.onGo({ ...props.place, studio: props.studio.studio_id, ...change });
    },
  });
  const reading = useRead('/api/v1/schedule/office', {
    studio_id: props.studio.studio_id,
    from: days[0] ?? '',
    to: days.at(-1) ?? '',
  });
  const sessions = reading.outcome?.type === 'ok' ? reading.outcome.value.items : [];
  const isLoading = reading.outcome === undefined || hours.reading.outcome === undefined;
  return {
    days,
    day,
    isNarrow,
    allStaff,
    personId,
    name,
    leaving,
    hours,
    sessions,
    sessionReading: reading,
    isLoading,
    timeZone,
  };
}

interface ViewProps extends HoursOfficeProps, HoursData {
  readonly open: HoursOpen | undefined;
  readonly actions: OpeningActions;
  readonly planning: HoursPlanning;
  readonly columns: ReturnType<typeof dayColumns>;
}

interface GridAreaProps {
  readonly studio: Studio;
  readonly staff: readonly HourPerson[];
  readonly personId: string;
  readonly hours: ReturnType<typeof useHours>;
  readonly sessions: readonly Session[];
  readonly sessionReading: Reading<ReadAnswer<'/api/v1/schedule/office'>>;
  readonly days: readonly string[];
  readonly today: string;
  readonly isLoading: boolean;
  readonly planning: HoursPlanning;
  readonly openId: string | undefined;
  readonly onOpen: (block: FreeBlock) => void;
}

function HoursGridArea(props: GridAreaProps) {
  const hoursOutcome = props.hours.reading.outcome;
  if (hoursOutcome !== undefined && hoursOutcome.type !== 'ok') {
    return <Shown reading={props.hours.reading}>{() => null}</Shown>;
  }
  const sessionsOutcome = props.sessionReading.outcome;
  if (sessionsOutcome !== undefined && sessionsOutcome.type !== 'ok') {
    return <Shown reading={props.sessionReading}>{() => null}</Shown>;
  }
  if (!props.hours.isRead) {
    return null;
  }
  return (
    <HoursGrid
      studio={props.studio}
      staff={props.staff}
      personId={props.personId}
      lines={props.hours.lines}
      sessions={props.sessions}
      days={props.days}
      today={props.today}
      isBusy={props.isLoading}
      moving={props.hours.moving}
      planning={props.planning}
      openId={props.openId}
      onOpen={props.onOpen}
    />
  );
}

function HoursOfficeBody(props: ViewProps) {
  const { studio, today, place, person, people, onGo, hours, actions, open } = props;
  const messages = useMessages();
  const openBlockId =
    open?.kind === 'block' ? blockStopId(open.block.day, open.block.from) : undefined;
  return (
    <div className={style['office']}>
      <HoursTools
        person={person}
        people={people}
        place={place}
        day={props.day}
        days={props.days}
        isNarrow={props.isNarrow}
        onGo={(change) => {
          actions.leaveWith(() => {
            onGo({ ...place, studio: studio.studio_id, ...change });
          });
        }}
        onPerson={(id) => {
          actions.leaveWith(() => {
            onGo({ ...place, studio: studio.studio_id, hours: id });
          });
        }}
        onAdd={(opener) => {
          const date = props.days.includes(today) ? today : (props.days[0] ?? today);
          actions.openNew(date, ADD_FROM, ADD_TO, opener);
        }}
        onDone={() => {
          actions.leaveWith(() => {
            onGo({ ...place, studio: studio.studio_id, hours: undefined });
          });
        }}
      />
      {studio.time_zone !== props.timeZone && (
        <p className={style['zone']}>{messages.schedulePage.clock(studio.time_zone)}</p>
      )}
      {props.isLoading && (
        <p aria-live="polite" className={style['heard']}>
          {messages.loading}
        </p>
      )}
      <Heard moving={hours.moving} />
      <div className={style['work']} data-moving-area="">
        <div className={style['grid']}>
          <HoursGridArea
            studio={studio}
            staff={props.allStaff}
            personId={props.personId}
            hours={hours}
            sessions={props.sessions}
            sessionReading={props.sessionReading}
            days={props.days}
            today={today}
            isLoading={props.isLoading}
            planning={props.planning}
            openId={openBlockId}
            onOpen={actions.openBlock}
          />
        </div>
        {open !== undefined && (
          <HoursPanel
            key={open.key}
            name={props.name}
            open={open}
            lines={hours.lines}
            isRead={hours.isRead}
            busy={hours.busy}
            today={today}
            moving={hours.moving}
            planning={props.planning}
            leaving={props.leaving}
            onWrite={hours.write}
            onClose={actions.close}
            onFinished={actions.finish}
            onMove={actions.move}
          />
        )}
        <div className={style['lower']} data-lower="">
          <HoursDoneLine moving={hours.moving} />
          <HoursBar moving={hours.moving} columns={props.columns} />
          <MovingRefusal moving={hours.moving} />
        </div>
      </div>
    </div>
  );
}

/** The calendar of one teacher's free hours, with the sessions beside them. */
export function HoursOffice(props: HoursOfficeProps) {
  const data = useHoursData(props);
  const { open, actions } = useOpening(data.hours.moving, data.leaving);
  const [mark] = useState(() => makeStore<PlanMark | undefined>(undefined));
  const [pull] = useState(() => makeStore<PlanMark | undefined>(undefined));
  const planning: HoursPlanning = {
    mark,
    pull,
    canPlan: data.hours.isRead && !data.hours.busy,
    preview: (next) => {
      pull.set(next);
    },
    openFromPlace: actions.openFromPlace,
  };
  const columns = dayColumns(data.days);
  return (
    <HoursOfficeBody
      {...props}
      {...data}
      open={open}
      actions={actions}
      planning={planning}
      columns={columns}
    />
  );
}
