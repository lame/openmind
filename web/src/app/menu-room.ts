import { type RefObject, useCallback, useLayoutEffect, useRef, useState } from 'react';

/** Under the page, as on a phone, or in the line above it, and how many groups that has room for. */
export type Room = 'under' | number;

const SMALL = 'not all and (width >= 62rem)';
/** Before it was on the screen once, for the button that the others are behind. */
const LIKELY_MORE = 90;

const small = (): MediaQueryList | undefined =>
  typeof window.matchMedia === 'function' ? window.matchMedia(SMALL) : undefined;

/** How many of these widths fit, with room for the button when not all do. */
export function howMany(widths: readonly number[], more: number, room: number): number {
  const ends = widths.map((_, at) => widths.slice(0, at + 1).reduce((sum, one) => sum + one, 0));
  return (ends.at(-1) ?? 0) <= room
    ? widths.length
    : ends.filter((end) => end + more <= room).length;
}

/**
 * How much of the menu there is room for. It never takes a second line, so it measures: a longer
 * language, larger letters or one more group need nothing here.
 */
export function useRoom(menu: RefObject<HTMLElement | null>, groups: readonly string[]): Room {
  const [room, setRoom] = useState<Room>(() =>
    small()?.matches === true ? 'under' : groups.length,
  );
  // What is behind the button keeps the width that it had in the line.
  const widths = useRef(new Map<string, number>());
  const names = groups.join(' ');
  const fit = useCallback(() => {
    const nav = menu.current;
    if (nav === null || small()?.matches === true) {
      setRoom('under');
      return;
    }
    const gap = Number.parseFloat(getComputedStyle(nav).columnGap) || 0;
    for (const one of nav.children) {
      if (one instanceof HTMLElement) {
        widths.current.set(one.dataset['item'] ?? 'more', one.offsetWidth + gap);
      }
    }
    const widthOf = (name: string) => widths.current.get(name) ?? 0;
    const more = widths.current.get('more') ?? LIKELY_MORE;
    setRoom(howMany(names.split(' ').map(widthOf), more, nav.clientWidth + gap));
  }, [menu, names]);
  // After each drawing, because a group may be new, or got an arrow.
  useLayoutEffect(() => {
    const nav = menu.current;
    if (nav === null) {
      return undefined;
    }
    const sizes = new ResizeObserver(fit);
    for (const one of [nav, ...nav.children]) {
      sizes.observe(one);
    }
    fit();
    return () => {
      sizes.disconnect();
    };
  });
  useLayoutEffect(() => {
    const media = small();
    media?.addEventListener('change', fit);
    return () => media?.removeEventListener('change', fit);
  }, [fit]);
  return room;
}
