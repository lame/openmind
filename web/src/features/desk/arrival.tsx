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

/** What someone most likely came for: the first booking of today that they can be checked in to. */
function cameFor({ bookings }: AtDesk, { time_zone }: Studio, now: Date): Booking | undefined {
  const today = dayIn(time_zone, now);
  return bookings.find(
    (one) =>
      one.check_in_open &&
      one.visit.state === 'booked' &&
      (one.visit.when.day === today || isNear(one, now)),
  );
}

const isNear = ({ visit }: Booking, now: Date): boolean =>
  new Date(visit.when.starts_at).getTime() - now.getTime() < NEAR;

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
    /** Near enough to check someone in without a look at what it is for. */
    isNear: (booking: Booking) => isNear(booking, now()),
    checkIn: async (found: AtDesk, booking: Booking): Promise<string | undefined> => {
      const { booking_id } = booking.visit;
      const outcome = await act({ studio_id, booking_id });
      return outcome.type === 'ok'
        ? texts.isHere(fullName(found.person), textOf(booking))
        : undefined;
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
  onDone: (said: string) => void;
  onOpen: (person: string) => void;
  clear: () => void;
}) {
  const texts = useMessages().deskPage;
  const arriving = useArriving(studio);
  const booking = arriving.cameFor(found);
  const name = fullName(found.person);
  const isHere = found.bookings.find(({ visit }) => visit.state === 'attended');
  const checkIn = async (one: Booking) => {
    const said = await arriving.checkIn(found, one);
    if (said !== undefined) {
      onDone(said);
      clear();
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
          clear();
        }}
      >
        {texts.openThem}
      </Button>
      <Failed failure={arriving.failure} />
    </>
  );
}
