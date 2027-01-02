import { useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { fullName } from '../domain/names.ts';
import type { Typed } from '../domain/typed.ts';
import { useMessages } from '../i18n/context.ts';
import type { Service } from './company.ts';
import type { Studio } from './own-studios.tsx';
import { ChoicesField, SelectField, TextField } from './form.tsx';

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

export const isInRoom = ({ delivery }: Service): boolean =>
  delivery === 'in_person' || delivery === 'hybrid';

const numberOrZero = (text: string): number => {
  const number = Number(text.trim());
  return Number.isSafeInteger(number) ? number : 0;
};

/** How something is held: the same questions for one time and for a series. */
export function PlanFields({
  studio,
  service,
  plan,
  onChange,
}: {
  studio: Studio;
  service: Service | undefined;
  plan: Plan;
  /** Told of each change while the fields are in a form that watches them. */
  onChange?: ((plan: Plan) => void) | undefined;
}) {
  const texts = useMessages().schedulePage;
  const { outcome } = useRead('/api/v1/instructors/staff', { studio_id: studio.studio_id });
  const staff = outcome?.type === 'ok' ? outcome.value.items : [];
  const [initial] = useState(plan);
  const inRoom = service === undefined || isInRoom(service);
  const online = service?.delivery !== 'in_person';
  const change = (part: Partial<Plan>) => {
    onChange?.({ ...plan, ...part });
  };
  return (
    <>
      <TextField
        name="plan.time"
        type="time"
        label={texts.time}
        value={initial.time}
        onType={(text) => {
          change({ time: text });
        }}
      />
      <TextField
        name="plan.minutes"
        type="number"
        label={texts.length}
        value={initial.minutes}
        onType={(text) => {
          change({ minutes: numberOrZero(text) });
        }}
      />
      {inRoom && (
        <TextField
          name="plan.capacity"
          type="number"
          label={texts.capacity}
          value={initial.capacity}
        />
      )}
      {online && (
        <TextField
          name="plan.online_capacity"
          type="number"
          label={texts.onlineCapacity}
          value={initial.online_capacity}
        />
      )}
      {inRoom && (
        <SelectField
          name="plan.room_id"
          label={texts.room}
          value={initial.room_id ?? ''}
          choices={[
            ['', texts.noRoom],
            ...studio.rooms.map(({ room_id, name }) => [room_id, name] as const),
          ]}
          onPick={(value) => {
            change({ room_id: value === '' ? null : value });
          }}
        />
      )}
      <SelectField
        // The one who was chosen can be picked only once the list is there.
        key={staff.length}
        name="plan.instructor_id"
        label={texts.instructor}
        value={initial.instructor_id ?? ''}
        choices={[
          ['', texts.noInstructor],
          ...staff.map((one) => [one.person_id, fullName(one)] as const),
        ]}
        onPick={(value) => {
          change({ instructor_id: value === '' ? null : value });
        }}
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
