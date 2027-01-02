import type { Schemas } from '../../api/client.ts';
import { minutesOf } from '../../domain/day-grid.ts';
import type { By, View } from './place.ts';

export type Session = Schemas['OfficeSession'];
export type StaffLine = Schemas['StaffLine'];

/** The order in which a day has its sessions. */
export const byTime = (a: Session, b: Session): number =>
  minutesOf(a.when.time) - minutesOf(b.when.time) || a.session_id.localeCompare(b.session_id);
type RoomInfo = Schemas['RoomInfo'];

type ColumnKind =
  'day' | 'teacher' | 'noTeacher' | 'otherTeacher' | 'room' | 'noRoom' | 'otherRoom';

export interface Column {
  readonly id: string;
  readonly day: string;
  readonly kind: ColumnKind;
  readonly who?: string | null;
  readonly room?: string | null;
}

export interface ColumnsInput {
  readonly view: Extract<View, 'day' | 'week'>;
  readonly days: readonly string[];
  readonly by: By;
  readonly isNarrow: boolean;
  readonly staff: readonly StaffLine[];
  readonly rooms: readonly RoomInfo[];
  readonly teachers: readonly string[];
  readonly room?: string | undefined;
  readonly sessions: readonly Session[];
}

interface Layout {
  readonly columns: readonly Column[];
  readonly sessions: readonly Session[];
}

const under = (value: string | null | undefined, chosen: readonly string[]): boolean =>
  chosen.length === 0 || (value != null && chosen.includes(value));

/** The sessions that the filters leave shown. */
export function shownSessions(
  sessions: readonly Session[],
  teachers: readonly string[],
  room: string | undefined,
): readonly Session[] {
  const chosenRoom = room === undefined || room === '' ? undefined : room;
  return sessions.filter(
    ({ plan }) =>
      under(plan.instructor_id, teachers) &&
      (chosenRoom === undefined || plan.room_id === chosenRoom),
  );
}

function teacherColumns(
  input: ColumnsInput,
  day: string,
  daySessions: readonly Session[],
): readonly Column[] {
  const own =
    input.teachers.length === 0
      ? input.staff
      : input.staff.filter((one) => input.teachers.includes(one.person_id));
  const team = new Set(input.staff.map(({ person_id }) => person_id));
  const columns: Column[] = own.map(({ person_id }) => ({
    id: `teacher:${person_id}`,
    day,
    kind: 'teacher',
    who: person_id,
  }));
  if (daySessions.some(({ plan }) => plan.instructor_id == null)) {
    columns.push({ id: 'teacher:none', day, kind: 'noTeacher', who: null });
  }
  const other = daySessions.some(
    ({ plan }) => plan.instructor_id != null && !team.has(plan.instructor_id),
  );
  if (other) {
    columns.push({ id: 'teacher:other', day, kind: 'otherTeacher', who: null });
  }
  return columns;
}

function roomColumns(
  input: ColumnsInput,
  day: string,
  daySessions: readonly Session[],
): readonly Column[] {
  const own =
    input.room === undefined
      ? input.rooms
      : input.rooms.filter(({ room_id }) => room_id === input.room);
  const inStudio = new Set(input.rooms.map(({ room_id }) => room_id));
  const columns: Column[] = own.map(({ room_id }) => ({
    id: `room:${room_id}`,
    day,
    kind: 'room',
    room: room_id,
  }));
  if (daySessions.some(({ plan }) => plan.room_id == null)) {
    columns.push({ id: 'room:none', day, kind: 'noRoom', room: null });
  }
  const other = daySessions.some(({ plan }) => plan.room_id != null && !inStudio.has(plan.room_id));
  if (other) {
    columns.push({ id: 'room:other', day, kind: 'otherRoom', room: null });
  }
  return columns;
}

/** What stands in which column of the time grid, and which sessions are shown. */
export function layoutOf(input: ColumnsInput): Layout {
  const shown = shownSessions(input.sessions, input.teachers, input.room);
  const { view, days, by, isNarrow } = input;
  const day = days[0] ?? '';
  if (view === 'week' || isNarrow || by === 'one') {
    const columns = days.map((one): Column => ({ id: `day:${one}`, day: one, kind: 'day' }));
    return { columns, sessions: shown };
  }
  const daySessions = shown.filter((one) => one.when.day === day);
  const columns =
    by === 'room' ? roomColumns(input, day, daySessions) : teacherColumns(input, day, daySessions);
  return { columns, sessions: shown };
}

interface Where {
  readonly day: string;
  readonly who?: string | null | undefined;
  readonly room?: string | null | undefined;
}

/** The column that something at this place stands in, among those of one day. */
export function columnIdAt(where: Where, columns: readonly Column[]): string | undefined {
  const own = columns.filter((one) => one.day === where.day);
  const firstDay = own.find(({ kind }) => kind === 'day');
  if (firstDay !== undefined) {
    return firstDay.id;
  }
  const teacher = own.find(({ kind, who }) => kind === 'teacher' && who === where.who);
  if (teacher !== undefined) {
    return teacher.id;
  }
  const room = own.find(({ kind, room }) => kind === 'room' && room === where.room);
  return room === undefined ? specialIdOf(where, own) : room.id;
}

function specialIdOf(where: Where, own: readonly Column[]): string | undefined {
  const byRoom = own.some(
    ({ kind }) => kind === 'room' || kind === 'noRoom' || kind === 'otherRoom',
  );
  if (byRoom) {
    return where.room == null
      ? own.find(({ kind }) => kind === 'noRoom')?.id
      : own.find(({ kind }) => kind === 'otherRoom')?.id;
  }
  return where.who == null
    ? own.find(({ kind }) => kind === 'noTeacher')?.id
    : own.find(({ kind }) => kind === 'otherTeacher')?.id;
}

/** The column that a session stands in, among those of one day. */
export const columnIdOf = (session: Session, columns: readonly Column[]): string | undefined =>
  columnIdAt(
    {
      day: session.when.day,
      who: session.plan.instructor_id,
      room: session.plan.room_id,
    },
    columns,
  );
