import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import type { ReadPath } from '../api/client.ts';
import { useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

/** Many screens hear of a change at once. They do not all ask at once. */
const SPREAD = 1_000;

/** How many people an email would reach takes the server a moment, and it changes with every booking. */
const TOO_SLOW: ReadPath = '/api/v1/marketing/campaigns/audience';

/** Reads what is on the screen again when someone changed it elsewhere. */
export function useLiveUpdates(): void {
  const queries = useQueryClient();
  const { listen, chance } = usePlatform();
  const person = useMe()?.person_id;
  useEffect(() => {
    if (person === undefined) {
      return;
    }
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = listen(() => {
      timer ??= setTimeout(() => {
        timer = undefined;
        void queries.invalidateQueries({ predicate: ({ queryKey: [path] }) => path !== TOO_SLOW });
      }, chance() * SPREAD);
    });
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, [person, listen, chance, queries]);
}
