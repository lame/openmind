import type { Schemas } from '../api/client.ts';
import { useAct } from '../api/hooks.ts';
import { timeText } from '../domain/days.ts';
import { fullName } from '../domain/names.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';
import { Button, Note } from '../ui/page.tsx';
import { useOffer } from './company.ts';
import { Failed } from './form.tsx';

type Session = Schemas['OfficeSession'];
type WhenFull = Schemas['WhenFull'];

/** Whoever books this shortly before a class is there for it. */
const SOON = 60 * 60 * 1_000;

/** "9:30 AM Slow Flow" */
export function useSessionText(): (session: Session) => string {
  const language = useLanguage();
  const { nameOf } = useOffer();
  return ({ when, service_id }) => `${timeText(when.time, language)} ${nameOf(service_id)}`;
}

const isFull = ({ booked, plan }: Session): boolean =>
  booked >= plan.capacity + plan.online_capacity;

/**
 * Books one person into one class with one press. A pass of theirs that fits is used, and without
 * one they pay at the desk. Shortly before the class, they can be checked in with the same press.
 */
export function BookAtDesk({
  studio,
  session,
  person,
  onDone,
}: {
  studio: string;
  session: Session;
  person: Pick<Schemas['PersonLine'], 'person_id' | 'given_name' | 'family_name'>;
  /** Gets what happened, in words. */
  onDone: (said: string) => void;
}) {
  const texts = useMessages().deskPage;
  const { now } = usePlatform();
  const what = useSessionText()(session);
  const booking = useAct('/api/v1/desk/book');
  const checking = useAct('/api/v1/desk/check-in');
  const name = fullName(person);
  const book = async (when_full: WhenFull, isHere: boolean) => {
    const booked = await booking.act({
      studio_id: studio,
      session_id: session.session_id,
      person_id: person.person_id,
      attendance: null,
      pass_id: null,
      pays_at_desk: false,
      when_full,
    });
    if (booked.type !== 'ok') {
      return;
    }
    if (!isHere) {
      onDone(texts.isBooked(name, what));
      return;
    }
    const { booking_id } = booked.value;
    const here = await checking.act({ studio_id: studio, booking_id });
    if (here.type === 'ok') {
      onDone(texts.isHere(name, what));
    }
  };
  // Only the places in the room may be taken, or someone was quicker.
  const wasFull =
    booking.failure?.type === 'problem' && booking.failure.problem.code === 'session_full';
  const busy = booking.busy || checking.busy;
  const isSoon = new Date(session.when.starts_at).getTime() - now().getTime() < SOON;
  const deed = (label: string, when_full: WhenFull, isHere = false) => (
    <Button
      quiet
      busy={busy}
      said={`${label}: ${name}, ${what}`}
      onPress={() => void book(when_full, isHere)}
    >
      {label}
    </Button>
  );
  return (
    <>
      {isFull(session) || wasFull ? (
        <>
          <Note>{texts.isFull}</Note>
          {deed(texts.toWait, 'wait')}
          {deed(texts.addPlace, 'add_place')}
        </>
      ) : (
        <>
          {isSoon && deed(texts.bookIn, 'refuse', true)}
          {deed(texts.bookNow, 'refuse')}
        </>
      )}
      <Failed failure={booking.failure ?? checking.failure} />
    </>
  );
}
