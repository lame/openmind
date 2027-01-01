import type { Schemas } from '../../api/client.ts';
import { useMe } from '../../parts/me.ts';

/** Whether the reader gives a class. */
export function useIsOwn(): (session: Schemas['OfficeSession']) => boolean {
  const id = useMe()?.person_id;
  return ({ plan }) => id !== undefined && plan.instructor_id === id;
}
