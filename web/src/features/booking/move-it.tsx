import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { usePlatform } from '../../platform/platform.ts';
import { dayIn, later } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { useClock } from '../../parts/clock.ts';
import { OldAndNew, TwoSteps } from '../../parts/two-steps.tsx';
import { Row } from '../../ui/page.tsx';
import { FreeTimes } from './free-times.tsx';
import { useOptionNames } from '../../parts/option-names.ts';

type Visit = Schemas['Visit'];

/** Takes a private session to another free time, with the same instructor. */
export function MoveIt({ visit }: { visit: Visit }) {
  const texts = useMessages().bookingPage;
  const nameOf = useOptionNames();
  const { now } = usePlatform();
  const { momentIn } = useClock();
  const { booking_id, studio_id, time_zone } = visit;
  const today = dayIn(time_zone, now());
  // The days around the one it is on now.
  const before = later(visit.when.day, -3);
  const [day, setDay] = useState<string | undefined>(before > today ? before : today);
  return (
    <OpenForm
      label={texts.move}
      said={`${texts.move}: ${nameOf(visit)}`}
      title={`${texts.moveTo}…`}
      isShow
    >
      {(close, cancel) => (
        <TwoSteps<string>
          title={texts.moveTo}
          choose={(onPick) => (
            <>
              <FreeTimes
                search={{
                  studio: { studio_id, time_zone },
                  option: visit.appointment_option_id ?? '',
                  // The server knows whose it is, with whom and where.
                  instructor: null,
                  person: null,
                  place: null,
                  moving: booking_id,
                }}
                day={day}
                onDay={setDay}
                onPick={({ when }) => {
                  onPick(when.starts_at);
                }}
                isShown={({ way, when }) =>
                  way === 'at_once' && when.starts_at !== visit.when.starts_at
                }
              />
              <Row>{cancel}</Row>
            </>
          )}
          sure={(starts_at, back) => (
            <ActForm
              path="/api/v1/appointments/move"
              submit={texts.move}
              read={() => ({ booking_id, starts_at, instructor_id: null })}
              onDone={close}
              more={
                <>
                  {back}
                  {cancel}
                </>
              }
            >
              <OldAndNew
                old={momentIn(time_zone, visit.when.starts_at)}
                next={momentIn(time_zone, starts_at)}
              />
            </ActForm>
          )}
        />
      )}
    </OpenForm>
  );
}
