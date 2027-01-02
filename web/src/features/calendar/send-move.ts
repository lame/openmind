import type { ActInput, Schemas } from '../../api/client.ts';
import { later, momentOn } from '../../domain/days.ts';
import { clockAt, type Spot } from '../../domain/moving.ts';
import { daysApart, shiftedDays } from '../../domain/series-shift.ts';
import { DAYS, type Plan } from '../../parts/plan-fields.tsx';
import type { Session } from './columns.ts';
import type { Held } from './held.ts';

interface MovingStudio {
  readonly studio_id: string;
  readonly time_zone: string;
}

interface SendMoveInput {
  readonly studio: MovingStudio;
  readonly session: Session;
  readonly to: Spot;
}

type MoveSent =
  | {
      readonly path: '/api/v1/sessions/change';
      readonly input: ActInput<'/api/v1/sessions/change'>;
    }
  | {
      readonly path: '/api/v1/appointments/move-for-client';
      readonly input: ActInput<'/api/v1/appointments/move-for-client'>;
    };

/** What is sent to put a session where it was moved, or nothing when a client is missing. */
export function sendMove({ studio, session, to }: SendMoveInput): MoveSent | undefined {
  if (session.appointment_option_id != null) {
    const booking = session.client?.booking_id;
    if (booking === undefined) {
      return undefined;
    }
    const time = clockAt(to.start);
    return {
      path: '/api/v1/appointments/move-for-client',
      input: {
        studio_id: studio.studio_id,
        booking_id: booking,
        starts_at: momentOn(studio.time_zone, { day: to.day, time }),
        instructor_id: to.who,
        version: session.version,
      },
    };
  }
  return {
    path: '/api/v1/sessions/change',
    input: {
      studio_id: studio.studio_id,
      session_id: session.session_id,
      day: to.day,
      plan: {
        ...session.plan,
        time: clockAt(to.start),
        minutes: to.minutes,
        instructor_id: to.who,
        room_id: to.room,
      },
      version: session.version,
    },
  };
}

/** Whether someone has to be asked before the session is moved. */
export function needsQuestion(held: Held): boolean {
  const { session } = held;
  if (session.appointment_option_id != null || session.series_id != null) {
    return true;
  }
  return session.booked > 0 || session.waiting > 0;
}

export type SeriesWay = 'none' | 'today' | 'far' | 'changed' | 'open';

type Series = Schemas['SeriesInfo'];

/** Whether the whole series can move along, and if not, why. */
export function seriesWay(held: Held, today: string, series: Series | undefined): SeriesWay {
  if (held.session.series_id == null || series === undefined) {
    return 'none';
  }
  if (held.session.changed) {
    return 'changed';
  }
  if (held.session.when.day <= today || held.to.day <= today) {
    return 'today';
  }
  if (Math.abs(daysApart(held.from.day, held.to.day)) > 6) {
    return 'far';
  }
  return 'open';
}

/** The days of a week that repeat after the week shifts by so many days. */
export function shiftedRepeatDays(
  days: readonly Schemas['Day'][],
  by: number,
): readonly Schemas['Day'][] {
  return shiftedDays(
    days.map((day) => DAYS.indexOf(day)),
    by,
  ).map((place) => DAYS[place] ?? 'monday');
}

function movedPlan(held: Held, plan: Plan): Plan {
  const { from, to } = held;
  return {
    ...plan,
    ...(from.start === to.start ? {} : { time: clockAt(to.start) }),
    ...(from.minutes === to.minutes ? {} : { minutes: to.minutes }),
    ...(from.who === to.who ? {} : { instructor_id: to.who }),
    ...(from.room === to.room ? {} : { room_id: to.room }),
  };
}

/** What is sent to move the whole series from this session on. */
export function seriesInput(
  studio_id: string,
  held: Held,
  series: Series,
): ActInput<'/api/v1/series/change'> {
  const shift = daysApart(held.from.day, held.to.day);
  return {
    studio_id,
    series_id: series.series_id,
    from: held.from.day,
    repeats: {
      ...series.repeats,
      days: shiftedRepeatDays(series.repeats.days, shift),
      until: series.repeats.until == null ? null : later(series.repeats.until, shift),
    },
    plan: movedPlan(held, series.plan),
    shift_days: shift,
    version: series.version,
  };
}

export type UndoSent =
  | {
      readonly path: '/api/v1/sessions/change';
      readonly input: ActInput<'/api/v1/sessions/change'>;
    }
  | {
      readonly path: '/api/v1/appointments/move-for-client';
      readonly input: ActInput<'/api/v1/appointments/move-for-client'>;
    }
  | {
      readonly path: '/api/v1/series/change';
      readonly input: ActInput<'/api/v1/series/change'>;
    };

interface SendUndoInput {
  readonly studio: MovingStudio;
  readonly held: Held;
  readonly series: Series | undefined;
  readonly newSeriesId: string | undefined;
}

/** What is sent to put back what was moved, or nothing when it cannot be put back. */
export function sendUndo({
  studio,
  held,
  series,
  newSeriesId,
}: SendUndoInput): UndoSent | undefined {
  if (series !== undefined && newSeriesId !== undefined) {
    const shift = daysApart(held.from.day, held.to.day);
    return {
      path: '/api/v1/series/change',
      input: {
        studio_id: studio.studio_id,
        series_id: newSeriesId,
        from: held.to.day,
        repeats: series.repeats,
        plan: series.plan,
        shift_days: shift === 0 ? 0 : -shift,
        version: 1,
      },
    };
  }
  const { session } = held;
  if (session.appointment_option_id != null) {
    const booking = session.client?.booking_id;
    if (booking === undefined) {
      return undefined;
    }
    return {
      path: '/api/v1/appointments/move-for-client',
      input: {
        studio_id: studio.studio_id,
        booking_id: booking,
        starts_at: session.when.starts_at,
        instructor_id: session.plan.instructor_id,
        version: session.version + 1,
      },
    };
  }
  return {
    path: '/api/v1/sessions/change',
    input: {
      studio_id: studio.studio_id,
      session_id: session.session_id,
      day: session.when.day,
      plan: session.plan,
      version: session.version + 1,
    },
  };
}
