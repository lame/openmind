import { type RefObject, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { type Typed, typed } from '../../domain/typed.ts';
import type { Channel } from './facts.ts';

export type Body = Schemas['PostBody'];
export type Kind = Schemas['PostKind'];

export const KINDS: readonly Kind[] = ['image', 'carousel', 'reel', 'story', 'video', 'text'];

export const readKind = (typed: Typed): Kind =>
  KINDS.find((one) => one === typed.text('kind')) ?? 'image';

export const readBody = (typed: Typed): Body => ({
  title: typed.text('body.title'),
  text: typed.text('body.text'),
  first_comment: typed.text('body.first_comment'),
  media: typed.all('body.media'),
});

/** What the form around `place` says, with every letter. Missing at first. */
export function useSaid(): {
  readonly place: RefObject<HTMLDivElement | null>;
  readonly said: Typed | undefined;
} {
  const place = useRef<HTMLDivElement>(null);
  const [said, setSaid] = useState<Typed>();
  useEffect(() => {
    const form = place.current?.closest('form');
    const read = () => {
      setSaid(form ? typed(new FormData(form)) : undefined);
    };
    read();
    form?.addEventListener('input', read);
    return () => form?.removeEventListener('input', read);
  }, []);
  return { place, said };
}

/** A new post goes to those picked in the form. One that is there already has its channel. */
export function pickedOf(
  channels: readonly Channel[],
  said: Typed | undefined,
  isNew: boolean,
): readonly Channel[] {
  const ids = said?.all('channel_ids') ?? [];
  return isNew ? channels.filter(({ channel_id }) => ids.includes(channel_id)) : channels;
}
