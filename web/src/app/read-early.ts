import type { QueryClient } from '@tanstack/react-query';
import type { RouterHistory } from '@tanstack/react-router';
import type { Api } from '../api/client.ts';
import { readEarly } from '../api/hooks.ts';
import { isDay } from '../domain/days.ts';
import { weekToRead, withTimetable } from '../features/home/public-week.tsx';
import { weekAt } from '../parts/week-of-studio.tsx';
import type { Platform } from '../platform/platform.ts';

interface Around {
  readonly api: Api;
  readonly queries: QueryClient;
  readonly history: RouterHistory;
  readonly platform: Platform;
}

/**
 * Asks for the week of the start page as soon as the program runs. The page itself would ask only
 * after its texts are there and each thing before it was shown, which a slow phone feels. What was
 * asked here waits for the page. What failed is asked again there, unless the page is waiting for it already.
 */
export async function readStartEarly({ api, queries, history, platform }: Around): Promise<void> {
  const { pathname, search } = history.location;
  if (pathname !== '/') {
    return;
  }
  const at = { api, queries };
  const place = new URLSearchParams(search);
  const [studio, day = ''] = [place.get('studio') ?? undefined, place.get('day') ?? undefined];
  void readEarly(at, '/api/v1/services');
  void readEarly(at, '/api/v1/instructors');
  const studios = await readEarly(at, '/api/v1/studios');
  if (studios.type !== 'ok') {
    return;
  }
  const wanted = { studio, ...(isDay(day) && { day }) };
  const week = weekAt(withTimetable(studios.value.items), wanted, platform);
  if (week.studio !== undefined) {
    void readEarly(at, '/api/v1/schedule', weekToRead(week.studio, week.days));
  }
}
