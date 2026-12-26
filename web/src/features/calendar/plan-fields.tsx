import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import type { Service } from '../../parts/company.ts';
import { ChoicesField, SelectField, TextField } from '../../parts/form.tsx';

export type Studio = Schemas['StudioInfo'] & { readonly rooms: readonly Schemas['RoomInfo'][] };
export type Plan = Schemas['Plan'];
export type Repeats = Schemas['Repeats'];

export const DAYS = [
  'monday',
  'tuesday',
  'wednesday',
  'thursday',
  'friday',
  'saturday',
  'sunday',
] as const satisfies readonly Schemas['Day'][];

export const readPlan = (typed: Typed): Plan => ({
  time: typed.text('plan.time'),
  minutes: typed.number('plan.minutes'),
  capacity: typed.number('plan.capacity'),
  online_capacity: typed.number('plan.online_capacity'),
  room_id: typed.maybe('plan.room_id'),
  instructor_id: typed.maybe('plan.instructor_id'),
});

export const readRepeats = (typed: Typed, everyWeeks: number): Repeats => ({
  days: DAYS.filter((day) => typed.all('repeats.days').includes(day)),
  every_weeks: everyWeeks,
  until: typed.maybe('repeats.until'),
});

/** What a new plan for this service starts from. */
export const usualPlan = (service: Service): Plan => ({
  time: '09:00',
  minutes: service.minutes,
  capacity: isInRoom(service) ? service.default_capacity : 0,
  online_capacity: isInRoom(service) ? 0 : service.default_capacity,
  room_id: null,
  instructor_id: null,
});

const isInRoom = ({ delivery }: Service): boolean =>
  delivery === 'in_person' || delivery === 'hybrid';

/** How something is held: the same questions for one time and for a series. */
export function PlanFields({
  studio,
  service,
  plan,
}: {
  studio: Studio;
  service: Service | undefined;
  plan: Plan;
}) {
  const texts = useMessages().schedulePage;
  const { outcome } = useRead('/api/v1/instructors/staff', { studio_id: studio.studio_id });
  const staff = outcome?.type === 'ok' ? outcome.value.items : [];
  const inRoom = service === undefined || isInRoom(service);
  const online = service?.delivery !== 'in_person';
  return (
    <>
      <TextField name="plan.time" type="time" label={texts.time} value={plan.time} />
      <TextField name="plan.minutes" type="number" label={texts.length} value={plan.minutes} />
      {inRoom && (
        <TextField
          name="plan.capacity"
          type="number"
          label={texts.capacity}
          value={plan.capacity}
        />
      )}
      {online && (
        <TextField
          name="plan.online_capacity"
          type="number"
          label={texts.onlineCapacity}
          value={plan.online_capacity}
        />
      )}
      {inRoom && (
        <SelectField
          name="plan.room_id"
          label={texts.room}
          value={plan.room_id ?? ''}
          choices={[
            ['', texts.noRoom],
            ...studio.rooms.map(({ room_id, name }) => [room_id, name] as const),
          ]}
        />
      )}
      <SelectField
        // The one who was chosen can be picked only once the list is there.
        key={staff.length}
        name="plan.instructor_id"
        label={texts.instructor}
        value={plan.instructor_id ?? ''}
        choices={[
          ['', texts.noInstructor],
          ...staff.map((one) => [one.person_id, fullName(one)] as const),
        ]}
      />
    </>
  );
}

export function RepeatFields({ repeats }: { repeats: Repeats }) {
  const texts = useMessages().schedulePage;
  return (
    <>
      <ChoicesField
        name="repeats.days"
        kind="any"
        label={texts.days}
        chosen={repeats.days}
        choices={DAYS.map((day) => [day, texts.weekdays[day]])}
      />
      <TextField
        name="repeats.until"
        type="date"
        label={texts.until}
        hint={texts.untilHint}
        value={repeats.until ?? ''}
      />
    </>
  );
}
