import { useEffect } from 'react';
import type { RouterHistory } from '@tanstack/react-router';
import { isPassing, type Schemas } from '../api/client.ts';
import { useApi } from '../api/context.ts';
import { isCode } from '../domain/discount.ts';
import { DISCOUNT, keepCode } from '../parts/brought-code.ts';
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
 * leave the address, or each time the page is opened again would count as a new arrival. A discount
 * code is kept too, for when the person buys something.
 */
export function takeArrival(history: RouterHistory, kept: Kept): void {
  const { pathname, search, hash } = history.location;
  const tags = [...new URLSearchParams(search)];
  const code = new URLSearchParams(search).get(DISCOUNT) ?? '';
  const arrival = read(search);
  if (isCode(code)) {
    keepCode(kept, code);
  }
  if (arrival !== undefined) {
    keep(arrival, kept);
  }
  const isTaken = (name: string) =>
    name === DISCOUNT || (arrival !== undefined && name.startsWith('utm_'));
  const others = tags.filter(([name]) => !isTaken(name));
  if (others.length === tags.length) {
    return;
  }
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
