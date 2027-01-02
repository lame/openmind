import { useQueryClient } from '@tanstack/react-query';
import { useEffect } from 'react';
import { readAfterOthers } from '../api/hooks.ts';
import { isDeskOnly, useMe } from '../parts/me.ts';
import { usePlatform } from '../platform/platform.ts';

/** Many screens hear of a change at once. They do not all ask at once. */
const SPREAD = 1_000;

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
        void readAfterOthers(queries);
      }, chance() * SPREAD);
    });
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, [person, needsSecondFactor, isAtDesk, listen, chance, queries]);
}
