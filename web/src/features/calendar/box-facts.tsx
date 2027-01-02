import { useRead } from '../../api/hooks.ts';
import { dayText } from '../../domain/days.ts';
import { clockShort, spanText } from '../../domain/short-times.ts';
import { fullName } from '../../domain/names.ts';
import { teacherColor } from '../../domain/teacher-color.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import { useOffer } from '../../parts/company.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import type { Session, StaffLine } from './columns.ts';
import { useIsOwn } from './own.ts';

export type MarkFacts =
  | { readonly kind: 'draft' }
  | { readonly kind: 'waiting'; readonly people: number }
  | { readonly kind: 'few'; readonly places: number };

type TeacherTone = 'known' | 'none' | 'unknown';

export interface BoxFacts {
  readonly time: string;
  readonly name: string;
  readonly teacher: string | undefined;
  readonly teacherFull: string | undefined;
  readonly teacherTone: TeacherTone;
  readonly room: string | undefined;
  readonly fill: string | undefined;
  readonly mark: MarkFacts | undefined;
  readonly color: string;
  readonly isOver: boolean;
  readonly isOwn: boolean;
  readonly isPrivate: boolean;
  readonly isCancelled: boolean;
  readonly isDraft: boolean;
  /** What stands on no box, or only in short. It is said after what one sees. */
  readonly said: string;
}

/** The name that a studio uses for one of its team, short where it is clear. */
export function shortNameOf(one: StaffLine, all: readonly StaffLine[]): string {
  const same = all.filter((other) => other.given_name === one.given_name).length > 1;
  const short = one.given_name.trim();
  return same || short === '' ? fullName(one) : short;
}

export const isSessionOver = (session: Session, at: Date): boolean =>
  new Date(session.when.ends_at).getTime() <= at.getTime();

const markOf = (input: {
  readonly isDraft: boolean;
  readonly isPrivate: boolean;
  readonly isOver: boolean;
  readonly waiting: number;
  readonly left: number;
}): MarkFacts | undefined => {
  if (input.isDraft) {
    return { kind: 'draft' };
  }
  if (input.isOver || input.isPrivate) {
    return undefined;
  }
  if (input.waiting > 0) {
    return { kind: 'waiting', people: input.waiting };
  }
  return input.left > 0 && input.left < 3 ? { kind: 'few', places: input.left } : undefined;
};

function useStaffRead(studioId: string): {
  readonly staff: readonly StaffLine[];
  readonly isRead: boolean;
} {
  const { outcome } = useRead('/api/v1/instructors/staff', { studio_id: studioId });
  return {
    staff: outcome?.type === 'ok' ? outcome.value.items : [],
    isRead: outcome?.type === 'ok',
  };
}

const colorOf = (id: string | null, staff: readonly StaffLine[]): string => {
  if (id === null) {
    return 'var(--quiet)';
  }
  return (
    teacherColor(
      id,
      staff.map((one) => one.person_id),
    ) ?? 'var(--quiet)'
  );
};

function privateWordOf(session: Session, texts: Messages['calendarPage']): string {
  const name = session.client == null ? '' : fullName(session.client);
  return name === '' ? texts.isPrivate : name;
}

function fillOf(input: {
  readonly isPrivate: boolean;
  readonly privateWord: string;
  readonly isCancelled: boolean;
  readonly isDraft: boolean;
  readonly booked: number;
  readonly places: number;
  readonly messages: Messages;
}): string | undefined {
  const { schedulePage } = input.messages;
  if (input.isPrivate) {
    return input.privateWord;
  }
  if (input.isCancelled) {
    return schedulePage.cancelled;
  }
  return input.isDraft ? undefined : `${String(input.booked)}/${String(input.places)}`;
}

type FactsOf = (session: Session, showRoom?: boolean) => BoxFacts;

/** What is shown and said of the sessions of one studio, read once for all of them. */
export function useBoxFacts(studio: Studio): FactsOf {
  const messages = useMessages();
  const { calendarPage: texts } = messages;
  const language = useLanguage();
  const { now } = usePlatform();
  const { nameOf } = useOffer();
  const isOwn = useIsOwn();
  const { staff, isRead } = useStaffRead(studio.studio_id);
  return (session, showRoom = false) => {
    const { plan, when, state, booked, kept, waiting } = session;
    const name = nameOf(session.service_id);
    const time = clockShort(when.time, language);
    const places = plan.capacity + plan.online_capacity;
    const isPrivate = session.appointment_option_id != null;
    const isDraft = state === 'draft';
    const isCancelled = state === 'cancelled';
    const isOver = isSessionOver(session, now());
    const person =
      plan.instructor_id == null
        ? undefined
        : staff.find(({ person_id }) => person_id === plan.instructor_id);
    const room = studio.rooms.find(({ room_id }) => room_id === plan.room_id)?.name;
    const teacher = teacherOf({
      showRoom,
      hasRooms: studio.rooms.length > 0,
      room,
      roomId: plan.room_id,
      instructorId: plan.instructor_id,
      person,
      staff,
      isRead,
      texts,
    });
    const privateWord = privateWordOf(session, texts);
    const fill = fillOf({
      isPrivate,
      privateWord,
      isCancelled,
      isDraft,
      booked: booked - kept,
      places,
      messages,
    });
    const mark = markOf({ isDraft, isPrivate, isOver, waiting, left: places - booked });
    const own = isOwn(session);
    const said = saidOf({
      session,
      staffRead: isRead,
      teacher: person === undefined ? undefined : fullName(person),
      room,
      waiting,
      isOver,
      isOwn: own,
      language,
      messages,
      privateWord,
    });
    return {
      time,
      name,
      teacher: teacher.text,
      teacherFull: person === undefined ? undefined : fullName(person),
      teacherTone: teacher.tone,
      room,
      fill,
      mark,
      color: colorOf(plan.instructor_id, staff),
      isOver,
      isOwn: own,
      isPrivate,
      isCancelled,
      isDraft,
      said,
    };
  };
}

interface TeacherInput {
  readonly showRoom: boolean;
  /** A studio without rooms is not told at each class that it has none. */
  readonly hasRooms: boolean;
  readonly room: string | undefined;
  readonly roomId: string | null;
  readonly instructorId: string | null;
  readonly person: StaffLine | undefined;
  readonly staff: readonly StaffLine[];
  readonly isRead: boolean;
  readonly texts: Messages['calendarPage'];
}

function teacherOf(input: TeacherInput): {
  readonly text: string | undefined;
  readonly tone: TeacherTone;
} {
  if (input.showRoom) {
    if (!input.hasRooms) {
      return { text: undefined, tone: 'known' };
    }
    const known = input.room !== undefined;
    return {
      text: known ? input.room : input.roomId === null ? input.texts.noRoom : undefined,
      tone: known ? 'known' : 'unknown',
    };
  }
  if (input.instructorId === null) {
    return { text: input.texts.noTeacher, tone: 'none' };
  }
  if (!input.isRead) {
    return { text: undefined, tone: 'unknown' };
  }
  return input.person === undefined
    ? { text: undefined, tone: 'unknown' }
    : { text: shortNameOf(input.person, input.staff), tone: 'known' };
}

interface SaidInput {
  readonly session: Session;
  readonly staffRead: boolean;
  readonly teacher: string | undefined;
  readonly room: string | undefined;
  readonly waiting: number;
  readonly isOver: boolean;
  readonly isOwn: boolean;
  readonly language: string;
  readonly messages: Messages;
  readonly privateWord: string;
}

function fullSaid(session: Session, messages: Messages, privateWord: string): string {
  if (session.appointment_option_id != null) {
    const word = messages.calendarPage.isPrivate;
    return privateWord === word ? word : `${word}, ${privateWord}`;
  }
  if (session.state === 'cancelled') {
    return messages.schedulePage.cancelled;
  }
  if (session.state === 'draft') {
    return messages.schedulePage.states.draft;
  }
  const { plan } = session;
  return messages.deskPage.booked(
    session.booked - session.kept,
    plan.capacity + plan.online_capacity,
  );
}

function saidOf(input: SaidInput): string {
  const { session, language, messages } = input;
  const { when, plan } = session;
  const parts = [dayText(when.day, language), spanText(when.time, plan.minutes, language)];
  if (input.staffRead) {
    const who = plan.instructor_id === null ? messages.calendarPage.noTeacher : input.teacher;
    if (who !== undefined) {
      parts.push(who);
    }
  }
  if (input.room !== undefined) {
    parts.push(input.room);
  }
  parts.push(fullSaid(session, messages, input.privateWord));
  if (input.waiting > 0) {
    parts.push(messages.deskPage.waiting(input.waiting));
  }
  if (input.isOver) {
    parts.push(messages.calendarPage.over);
  }
  if (input.isOwn) {
    parts.push(messages.schedulePage.yours);
  }
  return parts.join(', ');
}
