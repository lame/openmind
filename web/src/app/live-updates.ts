import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

/** Many screens hear of a change at once. They do not all ask at once. */
const SPREAD = 1_000;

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
        void queries.invalidateQueries();
      }, chance() * SPREAD);
    });
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, [person, listen, chance, queries]);
}
