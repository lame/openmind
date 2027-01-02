import type { Schemas } from '../api/client.ts';
import { can, useMe } from './me.ts';
import type { Studio } from './own-studios.tsx';
import { useOfficeOptions, useStaff } from './staff.ts';

export type HourPerson = Schemas['StaffLine'];

/** Who in this studio may be shown free hours: all who give private sessions, or only oneself. */
export function useWhoseHours(studio: Studio): {
  readonly people: readonly HourPerson[];
  readonly isRead: boolean;
} {
  const me = useMe();
  const { staff, reading } = useStaff(studio.studio_id);
  const { options, reading: optionsReading } = useOfficeOptions();
  const plansAll = can(me, 'schedule.edit', studio.studio_id);
  const gives = (person: string): boolean =>
    options.some(({ option }) => option.staff.some(({ person_id }) => person_id === person));
  const people = staff.filter(
    ({ person_id }) => gives(person_id) && (plansAll || person_id === me?.person_id),
  );
  const isRead =
    me !== undefined && reading.outcome !== undefined && optionsReading.outcome !== undefined;
  return { people, isRead };
}
