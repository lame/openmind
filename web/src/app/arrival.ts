import { useEffect } from 'react';
import type { RouterHistory } from '@tanstack/react-router';
import { isPassing, type Schemas } from '../api/client.ts';
import { useApi } from '../api/context.ts';
import { useMe } from '../parts/me.ts';
import { type Kept, usePlatform } from '../platform/platform.ts';

type Arrival = Schemas['NoteArrival'];
const CAME_FROM = 'came_from';

function read(query: string): Arrival | undefined {
  const tags = new URLSearchParams(query);
  const campaign = tags.get('utm_campaign') ?? '';
  const [source, medium] = [tags.get('utm_source') ?? '', tags.get('utm_medium') ?? ''];
  return campaign === '' ? undefined : { campaign, source, medium };
}

const keep = ({ campaign, source, medium }: Arrival, kept: Kept): void => {
  const tags = { utm_campaign: campaign, utm_source: source, utm_medium: medium };
  kept.put(CAME_FROM, new URLSearchParams(tags).toString());
};

/**
 * Keeps the tags of the address in this tab until the person signs in, perhaps at another site. They
 * leave the address, or each time the page is opened again would count as a new arrival.
 */
export function takeArrival(history: RouterHistory, kept: Kept): void {
  const { pathname, search, hash } = history.location;
  const arrival = read(search);
  if (arrival === undefined) {
    return;
  }
  keep(arrival, kept);
  const others = [...new URLSearchParams(search)].filter(([name]) => !name.startsWith('utm_'));
  const query = new URLSearchParams(others).toString();
  history.replace(`${pathname}${query === '' ? '' : `?${query}`}${hash}`);
}

/** Tells the studio which plan brought someone, once they signed in and never before. */
export function useArrival(): void {
  const api = useApi();
  const { kept } = usePlatform();
  const person = useMe()?.person_id;
  useEffect(() => {
    const arrival = person === undefined ? undefined : read(kept.take(CAME_FROM) ?? '');
    if (arrival === undefined) {
      return;
    }
    void api.act('/api/v1/me/arrivals/note', arrival, crypto.randomUUID()).then((outcome) => {
      if (isPassing(outcome)) {
        // It is told the next time the page is opened in this tab.
        keep(arrival, kept);
      }
    });
  }, [person, api, kept]);
}
