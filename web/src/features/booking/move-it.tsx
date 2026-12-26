import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct } from '../../api/hooks.ts';
import { usePlatform } from '../../platform/platform.ts';
import { dayIn, later } from '../../domain/days.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { FreeTimes } from './free-times.tsx';
import { useOptionNames } from './options.ts';

/** Takes a private session to another free time, with the same instructor. */
export function MoveIt({ visit }: { visit: Schemas['Visit'] }) {
  const texts = useMessages().bookingPage;
  const nameOf = useOptionNames();
  return (
    <OpenForm
      label={texts.move}
      said={`${texts.move}: ${nameOf(visit)}`}
      title={`${texts.moveTo}…`}
    >
      {(close, cancel) => (
        <>
          <Times visit={visit} onDone={close} />
          {cancel}
        </>
      )}
    </OpenForm>
  );
}

function Times({ visit, onDone }: { visit: Schemas['Visit']; onDone: () => void }) {
  const { now } = usePlatform();
  const today = dayIn(visit.time_zone, now());
  // The days around the one it is on now.
  const before = later(visit.when.day, -3);
  const [day, setDay] = useState<string | undefined>(before > today ? before : today);
  const moving = useAct('/api/v1/appointments/move');
  const { booking_id, studio_id, time_zone } = visit;
  const move = async (starts_at: string) => {
    const outcome = await moving.act({ booking_id, starts_at, instructor_id: null });
    if (outcome.type === 'ok') {
      onDone();
    }
  };
  return (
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
        busy={moving.busy}
        day={day}
        onDay={setDay}
        onPick={({ when }) => void move(when.starts_at)}
        isShown={({ way }) => way === 'at_once'}
      />
      <Failed failure={moving.failure} />
    </>
  );
}
