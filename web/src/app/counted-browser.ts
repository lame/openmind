import { useEffect } from 'react';
import { useApi } from '../api/context.ts';
import { type Me, useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

const COUNTED = 'browser_counted';

const isStaff = (me: Me): boolean => me.permissions.length > 0 || me.needs_second_factor;

const kindOf = (me: Me | null): string =>
  me === null ? 'visitor' : isStaff(me) ? 'staff' : 'client';

/**
 * Counts this browser once a day, and once more when someone signs in, so that the studio sees how
 * many are too old for a safe connection. The server sees by itself what it counts.
 */
export function useCountedBrowser(isReady: boolean): void {
  const api = useApi();
  const { lasting, now } = usePlatform();
  const me = useMe();
  const kind = me === undefined ? undefined : kindOf(me);
  useEffect(() => {
    if (!isReady || kind === undefined) {
      return;
    }
    const day = now().toISOString().slice(0, 10);
    const [on, ...kinds] = (lasting.read(COUNTED) ?? '').split(' ');
    const before = on === day ? kinds : [];
    if (before.includes(kind)) {
      return;
    }
    void api.act('/api/v1/browsers/note', {}, crypto.randomUUID()).then((outcome) => {
      if (outcome.type === 'ok') {
        lasting.put(COUNTED, [day, ...before, kind].join(' '));
      }
    });
  }, [api, isReady, kind, lasting, now]);
}
