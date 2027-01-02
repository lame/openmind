import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';

export type Me = Schemas['Me'];
export type Permission = Schemas['Permission'];

/** Who is signed in. `null` for a visitor, `undefined` until it is known. */
export function useMe(): Me | null | undefined {
  const { outcome } = useRead('/api/v1/me');
  if (outcome === undefined) {
    return undefined;
  }
  return outcome.type === 'ok' ? outcome.value : null;
}

/** The same for what belongs to one studio, or, without one, to the whole company. */
export function canFor(
  me: Me | null | undefined,
  permission: Permission,
  studio: string | null | undefined,
): boolean {
  const held = me?.permissions.filter((one) => one.permission === permission) ?? [];
  return held.some(({ studio_id }) => studio_id == null || studio_id === studio);
}

/** Whether they hold it in the whole company, in this studio, or without a studio: anywhere. The
 * server asks again, so this only decides what to show. */
export function can(me: Me | null | undefined, permission: Permission, studio?: string): boolean {
  const held = me?.permissions.filter((one) => one.permission === permission) ?? [];
  return held.some(({ studio_id }) => studio === undefined || (studio_id ?? studio) === studio);
}

/** Whether they came in at the front desk with a PIN alone, so that only the work there is open. */
export const isDeskOnly = (me: Me | null | undefined): boolean => me?.desk != null && !me.desk.full;
