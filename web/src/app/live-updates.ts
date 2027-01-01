import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import type { ReadPath } from '../api/client.ts';
import { isDeskOnly, useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

/** Many screens hear of a change at once. They do not all ask at once. */
const SPREAD = 1_000;

/** These take the server a moment, and change with every booking or sale. */
const TOO_SLOW: ReadonlySet<unknown> = new Set<ReadPath>([
  '/api/v1/marketing/auto-emails/reach',
  '/api/v1/marketing/campaigns/audience',
  '/api/v1/marketing/codes/results',
  '/api/v1/marketing/plans/result',
  '/api/v1/marketing/referrals',
]);

/** Reads what is on the screen again when someone changed it elsewhere. */
export function useLiveUpdates(): void {
  const queries = useQueryClient();
  const { listen, chance } = usePlatform();
  const me = useMe();
  const person = me?.person_id;
  // The server decides what it tells when the connection opens, so a change opens a new one.
  const needsSecondFactor = me?.needs_second_factor;
  const isAtDesk = isDeskOnly(me);
  useEffect(() => {
    if (person === undefined || needsSecondFactor === undefined) {
      return;
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = listen(() => {
      timer ??= setTimeout(() => {
        timer = undefined;
        void queries.invalidateQueries({
          predicate: ({ queryKey: [path] }) => !TOO_SLOW.has(path),
        });
      }, chance() * SPREAD);
    });
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, [person, needsSecondFactor, isAtDesk, listen, chance, queries]);
}
