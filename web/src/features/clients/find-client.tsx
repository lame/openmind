import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useMessages } from '../../i18n/context.ts';
import { hasKeyboard, PAUSE } from '../../parts/find-at-desk.tsx';
import { Input } from '../../ui/field.tsx';

/** As on the server: one letter finds nobody, but one sign is a whole name in some languages. */
const isEnough = (typed: string): boolean => typed.length > 1 || /^\P{ASCII}$/u.test(typed);

/**
 * Finds while one types. The address follows, so going back from a client shows the same list. When
 * the address changes otherwise, as by a press on a group or a step back, the field follows it.
 */
export function FindClient({
  search,
  group,
  onSearch,
}: {
  search: string | undefined;
  /** Which list stands there when nobody is looked for. */
  group: string;
  onSearch: (search: string | undefined) => void;
}) {
  const texts = useMessages().clientsPage;
  const place = useRef<HTMLDivElement>(null);
  /** What waits for a short pause. */
  const [typed, setTyped] = useState<string>();
  /** What was typed here and is on its way to the address. */
  const sent = useRef(new Set<string>());
  const send = useEffectEvent((text: string) => {
    const next = isEnough(text) ? text : undefined;
    if (next !== search) {
      sent.current.add(next ?? '');
      onSearch(next);
    }
  });
  const follow = useEffectEvent(() => {
    if (sent.current.delete(search ?? '')) {
      return;
    }
    setTyped(undefined);
    const field = place.current?.querySelector('input');
    if (field != null) {
      field.value = search ?? '';
    }
  });
  useEffect(() => {
    if (hasKeyboard()) {
      // Going back from a client, the list stays where it was.
      place.current?.querySelector('input')?.focus({ preventScroll: true });
    }
  }, []);
  useEffect(() => {
    follow();
  }, [search, group]);
  useEffect(() => {
    if (typed === undefined) {
      return;
    }
    const wait = setTimeout(() => {
      send(typed.trim());
    }, PAUSE);
    return () => {
      clearTimeout(wait);
    };
  }, [typed]);
  return (
    <div ref={place} role="search">
      <Input
        name="search"
        type="search"
        label={texts.search}
        value={search}
        autoComplete="off"
        onType={setTyped}
      />
    </div>
  );
}
