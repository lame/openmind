import type { Clash } from '../../domain/clashes.ts';
import { timeText } from '../../domain/days.ts';
import { clockAt, type Spot } from '../../domain/moving.ts';
import { shortDayText, spanText } from '../../domain/short-times.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import type { Messages } from '../../i18n/messages.ts';
import type { Studio } from '../../parts/own-studios.tsx';
import { shortNameOf } from './box-facts.tsx';
import type { Session, StaffLine } from './columns.ts';
import type { DoneMove, UndoneState } from './held.ts';

interface NameLook {
  readonly nameOf: (serviceId: string) => string;
  readonly nameOfOption: (id: string | null | undefined) => string | undefined;
}

interface PlaceLook extends NameLook {
  readonly language: string;
  readonly staff: readonly StaffLine[];
  readonly studio: Pick<Studio, 'rooms'>;
}

/** Everything that the words of moving need to name one thing or another. */
export interface ClashLook extends PlaceLook {
  readonly sessions: readonly Session[];
  readonly texts: Messages['calendarPage']['moving'];
}

/** The look that the words of moving need, built once from what is on the screen. */
export function useClashLook(input: {
  readonly moving: NameLook;
  readonly studio: Studio;
  readonly staff: readonly StaffLine[];
  readonly sessions: readonly Session[];
}): ClashLook {
  const messages = useMessages();
  const language = useLanguage();
  return {
    texts: messages.calendarPage.moving,
    language,
    staff: input.staff,
    studio: input.studio,
    sessions: input.sessions,
    nameOf: input.moving.nameOf,
    nameOfOption: input.moving.nameOfOption,
  };
}

/** The name that the calendar shows for a session, private or not. */
export function sessionName(session: Session, look: NameLook): string {
  if (session.appointment_option_id == null) {
    return look.nameOf(session.service_id);
  }
  return look.nameOfOption(session.appointment_option_id) ?? look.nameOf(session.service_id);
}

/** The short name that the calendar uses for a teacher. */
export function teacherName(
  who: string | null | undefined,
  staff: readonly StaffLine[],
): string | undefined {
  if (who == null) {
    return undefined;
  }
  const person = staff.find((one) => one.person_id === who);
  return person === undefined ? undefined : shortNameOf(person, staff);
}

function roomName(room: string | null, studio: Pick<Studio, 'rooms'>): string | undefined {
  if (room === null) {
    return undefined;
  }
  return studio.rooms.find((one) => one.room_id === room)?.name;
}

/** The day, time, teacher and room of a spot, each only when there is one. */
export function placeParts(spot: Spot, look: PlaceLook): readonly string[] {
  const words = [
    shortDayText(spot.day, look.language),
    spanText(clockAt(spot.start), spot.minutes, look.language),
  ];
  const teacher = teacherName(spot.who, look.staff);
  if (teacher !== undefined) {
    words.push(teacher);
  }
  const room = roomName(spot.room, look.studio);
  if (room !== undefined) {
    words.push(room);
  }
  return words;
}

/** The same parts joined into one line of words. */
export const placeWords = (spot: Spot, look: PlaceLook): string =>
  placeParts(spot, look).join(', ');

function teacherClash(clash: { readonly with: string }, spot: Spot, look: ClashLook): string {
  const other = look.sessions.find((one) => one.session_id === clash.with);
  const teacher = teacherName(spot.who, look.staff) ?? '';
  const name = other === undefined ? '' : sessionName(other, look);
  return look.texts.teacherBusy(teacher, name);
}

/** What stands in the way at a spot, in words for the person. */
export function clashWords(clash: Clash, spot: Spot, look: ClashLook): string {
  switch (clash.kind) {
    case 'past':
      return look.texts.past;
    case 'room':
      return look.texts.roomTaken(roomName(spot.room, look.studio) ?? '');
    case 'teacher':
      return teacherClash(clash, spot, look);
  }
}

type MovingTexts = Messages['calendarPage']['moving'];

function whenWords(spot: Spot, language: string): string {
  return `${shortDayText(spot.day, language)}, ${timeText(clockAt(spot.start), language)}`;
}

/** What was moved, with where it now stands. */
export function doneSummary(done: DoneMove, look: ClashLook): string {
  const name = sessionName(done.held.session, look);
  const { from, to } = done.held;
  const isOnlyTime = from.minutes === to.minutes && from.who === to.who && from.room === to.room;
  const when = isOnlyTime ? whenWords(to, look.language) : placeWords(to, look);
  return done.isSeries ? look.texts.doneSeries(name, when) : look.texts.done(name, when);
}

/** What the line says about emails, if anything. */
export function emailWords(done: DoneMove, texts: MovingTexts): string {
  if (done.undone !== undefined) {
    return '';
  }
  switch (done.emailState) {
    case 'none':
      return '';
    case 'wait':
      return texts.emailsWait(done.emailCount);
    case 'sent':
      return `${texts.emailsSent} ${texts.undoSendsAnother}`;
  }
}

/** What the line says once it is put back. */
export function undoneWords(undone: UndoneState, texts: MovingTexts): string {
  switch (undone) {
    case 'none':
      return texts.putBack;
    case 'nobody':
      return `${texts.putBack} ${texts.nobodyGetsEmail}`;
    case 'another':
      return `${texts.putBack} ${texts.anotherEmailGoesOut}`;
  }
}

/** The words of the line, as whoever listens hears them. */
export function doneWords(done: DoneMove, look: ClashLook, isUndoShown: boolean): string {
  if (done.undone !== undefined) {
    return undoneWords(done.undone, look.texts);
  }
  const summary = doneSummary(done, look);
  const email = emailWords(done, look.texts);
  return [summary, email, isUndoShown ? look.texts.undo : ''].filter((one) => one !== '').join(' ');
}
