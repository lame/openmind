import type { Schemas } from '../../api/client.ts';
import { type Clash, clashOf, type Taken, usualIfFree, usualOf } from '../../domain/clashes.ts';
import { minutesOf } from '../../domain/day-grid.ts';
import { isDay } from '../../domain/days.ts';
import type { Spot } from '../../domain/moving.ts';
import type { Service } from '../../parts/company.ts';
import { isInRoom, type Plan, usualPlan } from '../../parts/plan-fields.tsx';
import type { OfficeOption } from '../../parts/staff.ts';
import type { Column, Session, StaffLine } from './columns.ts';
import { spotOf } from './held.ts';

export interface PlanTarget {
  readonly who?: string | null;
  readonly room?: string | null;
}

/** What the grid draws at the place that is being planned. */
export interface PlanMark {
  readonly spot: Spot;
  readonly name: string;
  readonly isPrivate: boolean;
}

export const OFTEN = { once: 0, weekly: 1, second: 2 } as const;
export type Often = keyof typeof OFTEN;
export const isOften = (text: string): text is Often => text in OFTEN;

const CLOCK = /^([01]\d|2[0-3]):[0-5]\d$/;

const isClock = (text: string): boolean => CLOCK.test(text);

/** What a column names for a place that is planned in it. */
export function targetOfColumn(column: Column): PlanTarget {
  switch (column.kind) {
    case 'teacher':
      return { who: column.who ?? null };
    case 'noTeacher':
      return { who: null };
    case 'room':
      return { room: column.room ?? null };
    case 'noRoom':
      return { room: null };
    case 'otherTeacher':
    case 'otherRoom':
    case 'day':
      return {};
  }
}

export const takenOf = (sessions: readonly Session[]): readonly Taken[] =>
  sessions
    .filter((one) => one.state !== 'cancelled')
    .map((one) => ({ id: one.session_id, ...spotOf(one) }));

/** What is in the way of a place that is being planned. */
export function clashOfMark(
  mark: PlanMark,
  sessions: readonly Session[],
  now: { readonly day: string; readonly time: string },
): Clash | undefined {
  // The server finds the room of a private session.
  const spot = mark.isPrivate ? { ...mark.spot, room: null } : mark.spot;
  return clashOf(spot, takenOf(sessions), { now });
}

interface UsualPlan {
  readonly who: string | null;
  readonly room: string | null;
}

const usualOfPlan = (plan: Plan): UsualPlan => ({
  who: plan.instructor_id,
  room: plan.room_id,
});

const plansOf = (
  serviceId: string,
  series: readonly Schemas['SeriesInfo'][],
  sessions: readonly Session[],
): readonly UsualPlan[] => [
  ...series.filter((one) => one.service_id === serviceId).map((one) => usualOfPlan(one.plan)),
  ...sessions
    .filter((one) => one.service_id === serviceId && one.state !== 'cancelled')
    .map((one) => usualOfPlan(one.plan)),
];

interface ClassPlanInput {
  readonly service: Service;
  readonly day: string;
  readonly time: string;
  readonly spanMinutes: number | undefined;
  readonly target: PlanTarget;
  readonly copy: Session | undefined;
  readonly series: readonly Schemas['SeriesInfo'][];
  readonly sessions: readonly Session[];
}

/** The plan that a new class begins with at this place. */
export function classPlanFor(input: ClassPlanInput): Plan {
  const { service, copy, time } = input;
  if (
    copy !== undefined &&
    copy.appointment_option_id == null &&
    copy.service_id === service.service_id
  ) {
    return {
      ...copy.plan,
      time,
      minutes: input.spanMinutes ?? copy.plan.minutes,
    };
  }
  const usual = usualPlan(service);
  const minutes = input.spanMinutes ?? service.minutes;
  const inRoom = isInRoom(service);
  const spot: Spot = {
    day: input.day,
    start: minutesOf(time),
    minutes,
    who: input.target.who ?? null,
    room: inRoom ? (input.target.room ?? null) : null,
  };
  const filled = usualIfFree(
    spot,
    usualOf(plansOf(service.service_id, input.series, input.sessions)),
    takenOf(input.sessions),
  );
  return {
    time,
    minutes,
    capacity: usual.capacity,
    online_capacity: usual.online_capacity,
    room_id: inRoom ? filled.room : null,
    instructor_id: filled.who,
  };
}

export const privateMinutesOf = (option: OfficeOption, copy: Session | undefined): number =>
  copy?.appointment_option_id === option.appointment_option_id
    ? copy.plan.minutes
    : option.option.minutes;

function isTeacherFree(input: {
  readonly who: string;
  readonly day: string;
  readonly start: number;
  readonly minutes: number;
  readonly others: readonly Taken[];
}): boolean {
  const probe: Spot = {
    day: input.day,
    start: input.start,
    minutes: input.minutes,
    who: null,
    room: null,
  };
  return usualIfFree(probe, { who: input.who, room: null }, input.others).who === input.who;
}

function ableFor(option: OfficeOption, staff: readonly StaffLine[]): readonly StaffLine[] {
  return staff.filter((one) =>
    option.option.staff.some(({ person_id }) => person_id === one.person_id),
  );
}

function freeTeacherFor(input: {
  readonly able: readonly StaffLine[];
  readonly day: string;
  readonly time: string;
  readonly minutes: number;
  readonly others: readonly Taken[];
}): string | undefined {
  const start = isClock(input.time) ? minutesOf(input.time) : 0;
  const free = input.able.find((one) =>
    isTeacherFree({
      who: one.person_id,
      day: input.day,
      start,
      minutes: input.minutes,
      others: input.others,
    }),
  );
  return (free ?? input.able[0])?.person_id;
}

interface PrivateTeacherInput {
  readonly option: OfficeOption | undefined;
  readonly staff: readonly StaffLine[];
  readonly target: PlanTarget;
  readonly day: string;
  readonly time: string;
  readonly minutes: number;
  readonly others: readonly Taken[];
  readonly copy: Session | undefined;
}

/** Who gives a private session to begin with. */
export function privateTeacherFor(input: PrivateTeacherInput): string | undefined {
  const { option, copy } = input;
  if (option === undefined) {
    return undefined;
  }
  if (copy?.appointment_option_id === option.appointment_option_id) {
    const teacher = copy.plan.instructor_id;
    if (teacher != null) {
      return teacher;
    }
  }
  const able = ableFor(option, input.staff);
  const column = input.target.who ?? null;
  if (column !== null && able.some(({ person_id }) => person_id === column)) {
    return column;
  }
  return freeTeacherFor({
    able,
    day: input.day,
    time: input.time,
    minutes: input.minutes,
    others: input.others,
  });
}

interface MarkInput {
  readonly date: string;
  readonly time: string;
  readonly minutes: number;
  readonly who: string | null;
  readonly room: string | null;
  readonly isPrivate: boolean;
  readonly name: string;
}

/** The place as the grid draws it, or nothing while the day or the time is not one. */
export function markOf(input: MarkInput): PlanMark | undefined {
  if (!isDay(input.date) || !isClock(input.time)) {
    return undefined;
  }
  const minutes = Number.isSafeInteger(input.minutes) ? input.minutes : 0;
  return {
    spot: {
      day: input.date,
      start: minutesOf(input.time),
      minutes,
      who: input.who,
      room: input.room,
    },
    name: input.name,
    isPrivate: input.isPrivate,
  };
}
