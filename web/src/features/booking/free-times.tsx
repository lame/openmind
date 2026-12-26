import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn, dayText, later, timeText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { WeekSteps } from '../../parts/week-of-studio.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Row } from '../../ui/page.tsx';

export type FreeTime = Schemas['FreeTimeInfo'];

/** Whose times, and for what. */
export interface Search {
  readonly studio: Pick<Schemas['StudioInfo'], 'studio_id' | 'time_zone'>;
  readonly option: string;
  readonly instructor: string | null;
  readonly person: string | null;
  readonly place: string | null;
  /** What is to be moved. */
  readonly moving?: string;
}

/** The free times of seven days, day by day. */
export function FreeTimes({
  search,
  day,
  onDay,
  onPick,
  busy = false,
  isShown = () => true,
}: {
  search: Search;
  /** The first of the seven days to show. Without it, today. */
  day: string | undefined;
  onDay: (day: string | undefined) => void;
  onPick: (time: FreeTime) => void;
  /** One was picked, and is on its way. */
  busy?: boolean;
  isShown?: (time: FreeTime) => boolean;
}) {
  const messages = useMessages();
  const { now, timeZone } = usePlatform();
  const { studio } = search;
  const today = dayIn(studio.time_zone, now());
  // From today and not from Monday: on a Saturday, most of the week is over.
  const first = day ?? today;
  const days = [0, 1, 2, 3, 4, 5, 6].map((place) => later(first, place));
  const reading = useRead('/api/v1/appointments/times', {
    studio_id: studio.studio_id,
    appointment_option_id: search.option,
    from: first,
    to: later(first, 6),
    instructor_id: search.instructor,
    person_id: search.person,
    client_place_id: search.place,
    moving: search.moving ?? null,
  });
  return (
    <>
      {studio.time_zone !== timeZone && (
        <Note>{messages.schedulePage.clock(studio.time_zone)}</Note>
      )}
      <Row>
        <WeekSteps first={first} onGo={onDay}>
          {null}
        </WeekSteps>
      </Row>
      <Shown reading={reading}>
        {({ items }) => (
          <Days days={days} times={items.filter(isShown)} busy={busy} onPick={onPick} />
        )}
      </Shown>
    </>
  );
}

function Days({
  days,
  times,
  busy,
  onPick,
}: {
  days: readonly string[];
  times: readonly FreeTime[];
  busy: boolean;
  onPick: (time: FreeTime) => void;
}) {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  if (times.length === 0) {
    return <p role="status">{texts.noTimes}</p>;
  }
  return days
    .map((day) => ({ day, own: once(times.filter(({ when }) => when.day === day)) }))
    .filter(({ own }) => own.length > 0)
    .map(({ day, own }) => (
      <section key={day} aria-label={dayText(day, language)}>
        <h3>{dayText(day, language)}</h3>
        <Row>
          {own.map((time) => {
            const at = timeText(time.when.time, language);
            const label = time.way === 'ask_first' ? texts.askTime(at) : at;
            return (
              <Button
                key={time.when.starts_at}
                quiet
                busy={busy}
                said={`${label}, ${dayText(day, language)}`}
                onPress={() => {
                  onPick(time);
                }}
              >
                {label}
              </Button>
            );
          })}
        </Row>
      </section>
    ));
}

/** Several instructors may be free at one time. It is shown once, as one to book if there is any. */
function once(times: readonly FreeTime[]): readonly FreeTime[] {
  const byStart = new Map<string, FreeTime>();
  for (const time of times) {
    const known = byStart.get(time.when.starts_at);
    if (known === undefined || (known.way !== 'at_once' && time.way === 'at_once')) {
      byStart.set(time.when.starts_at, time);
    }
  }
  return [...byStart.values()];
}
