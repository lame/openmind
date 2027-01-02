import { useAct } from '../../api/hooks.ts';
import { dayIn, timeText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOffer } from '../../parts/company.ts';
import type { AtDesk } from '../../parts/find-at-desk.tsx';
import { Failed } from '../../parts/form.tsx';
import type { Studio } from '../../parts/own-studios.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note } from '../../ui/page.tsx';

type Booking = AtDesk['bookings'][number];

/** Whoever comes for a class is rarely earlier. Close to midnight, it may begin on the next day. */
const NEAR = 3 * 60 * 60 * 1_000;

/** Whoever comes later than that to one class, and has another one, came for the other. */
const LATE = 15 * 60 * 1_000;

const untilStart = ({ visit }: Booking, now: Date): number =>
  new Date(visit.when.starts_at).getTime() - now.getTime();

/** Today's bookings that someone can still come for. */
function toCome({ bookings }: AtDesk, { time_zone }: Studio, now: Date): readonly Booking[] {
  const today = dayIn(time_zone, now);
  return bookings.filter(
    (one) =>
      one.check_in_open &&
      one.visit.state === 'booked' &&
      new Date(one.visit.when.ends_at) > now &&
      (one.visit.when.day === today || untilStart(one, now) < NEAR),
  );
}

/** What someone most likely came for. */
function cameFor(found: AtDesk, studio: Studio, now: Date): Booking | undefined {
  const all = toCome(found, studio, now);
  return all.find((one) => untilStart(one, now) > -LATE) ?? all[0];
}

/** What they came for without a doubt: the only thing now or soon. */
function surelyFor(found: AtDesk, studio: Studio, now: Date): Booking | undefined {
  // Whoever is here already came for that, and not for what follows.
  const isHere = found.bookings.some(
    ({ visit }) => visit.state === 'attended' && new Date(visit.when.ends_at) > now,
  );
  const [one, ...others] = toCome(found, studio, now).filter(
    (each) => untilStart(each, now) < NEAR,
  );
  return others.length === 0 && !isHere ? one : undefined;
}

/** What is said once someone is here. */
export interface Arrived {
  readonly said: string;
  /** Who it is, when a form of theirs is missing. It stops nobody, but the desk has to ask for it. */
  readonly unsigned?: AtDesk['person'] | undefined;
}

/** Checks someone in to what they came for, and says so in words. */
export function useArriving(studio: Studio) {
  const texts = useMessages().deskPage;
  const language = useLanguage();
  const { now } = usePlatform();
  const { nameOf } = useOffer();
  const { act, busy, failure } = useAct('/api/v1/desk/check-in');
  const { studio_id } = studio;
  const textOf = ({ visit }: Booking) =>
    `${timeText(visit.when.time, language)} ${nameOf(visit.service_id)}`;
  return {
    busy,
    failure,
    textOf,
    cameFor: (found: AtDesk) => cameFor(found, studio, now()),
    /** Clear enough to check someone in without a look at what it is for. */
    surelyFor: (found: AtDesk) => surelyFor(found, studio, now()),
    checkIn: async (found: AtDesk, booking: Booking): Promise<Arrived | undefined> => {
      const { booking_id } = booking.visit;
      const outcome = await act({ studio_id, booking_id });
      if (outcome.type !== 'ok') {
        return undefined;
      }
      const said = texts.isHere(fullName(found.person), textOf(booking));
      return { said, unsigned: found.missing_forms.length > 0 ? found.person : undefined };
    },
  };
}

/** What can be done at once with whoever was found. All else is behind "Open". */
export function Arrival({
  studio,
  found,
  onDone,
  onOpen,
  clear,
}: {
  studio: Studio;
  found: AtDesk;
  onDone: (arrived: Arrived) => void;
  onOpen: (person: string) => void;
  clear: (then: 'next' | 'opened') => void;
}) {
  const texts = useMessages().deskPage;
  const arriving = useArriving(studio);
  const booking = arriving.cameFor(found);
  const name = fullName(found.person);
  const isHere = found.bookings.find(({ visit }) => visit.state === 'attended');
  const checkIn = async (one: Booking) => {
    const arrived = await arriving.checkIn(found, one);
    if (arrived !== undefined) {
      onDone(arrived);
      clear('next');
    }
  };
  return (
    <>
      {booking !== undefined && (
        <>
          <Note>{arriving.textOf(booking)}</Note>
          <Button
            busy={arriving.busy}
            said={`${texts.checkIn}: ${name}, ${arriving.textOf(booking)}`}
            onPress={() => void checkIn(booking)}
          >
            {texts.checkIn}
          </Button>
        </>
      )}
      {booking === undefined && isHere !== undefined && (
        <Note>{`${texts.states.attended}: ${arriving.textOf(isHere)}`}</Note>
      )}
      <Button
        quiet
        said={`${texts.openThem}: ${name}`}
        onPress={() => {
          onOpen(found.person.person_id);
          clear('opened');
        }}
      >
        {texts.openThem}
      </Button>
      <Failed failure={arriving.failure} />
    </>
  );
}
