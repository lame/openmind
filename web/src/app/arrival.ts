import { useEffect } from 'react';
import type { Schemas } from '../api/client.ts';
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

/** Keeps the tags of the address in this tab until the person signs in, perhaps at another site. */
export function keepArrival(query: string, kept: Kept): void {
  const arrival = read(query);
  if (arrival !== undefined) {
    const { campaign, source, medium } = arrival;
    const tags = { utm_campaign: campaign, utm_source: source, utm_medium: medium };
    kept.put(CAME_FROM, new URLSearchParams(tags).toString());
  }
}

/** Tells the studio which plan brought someone, once they signed in and never before. */
export function useArrival(): void {
  const api = useApi();
  const { kept } = usePlatform();
  const person = useMe()?.person_id;
  useEffect(() => {
    const query = person === undefined ? '' : (kept.take(CAME_FROM) ?? '');
    const arrival = read(query);
    if (arrival === undefined) {
      return;
    }
    void api.act('/api/v1/me/arrivals/note', arrival, crypto.randomUUID()).then((outcome) => {
      if (outcome.type === 'offline') {
        // It is told the next time the page is opened in this tab.
        keepArrival(query, kept);
      }
    });
  }, [person, api, kept]);
}
