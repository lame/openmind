import { type RefObject, useEffect, useRef, useState } from 'react';
import { isArrow, stopAfter, type Stop } from '../../domain/arrows.ts';

interface ArrowsFacts {
  readonly stops: readonly Stop[];
  readonly below?: number | undefined;
  readonly openId?: string | undefined;
  readonly isOver?: ((id: string) => boolean) | undefined;
  readonly space?: ((id: string) => boolean) | undefined;
}

interface Arrows {
  readonly ref: RefObject<HTMLDivElement | null>;
  readonly tabIndexFor: (id: string) => 0 | -1;
}

const isSpace = (key: string): boolean => key === ' ' || key === 'Spacebar';

const stopOf = (target: EventTarget | null): string | undefined => {
  if (!(target instanceof Element)) {
    return undefined;
  }
  return target.closest('[data-stop]')?.getAttribute('data-stop') ?? undefined;
};

function pickTab(facts: ArrowsFacts, last: string | undefined): string | undefined {
  const has = (id: string | undefined): string | undefined =>
    id !== undefined && facts.stops.some((one) => one.id === id) ? id : undefined;
  return (
    has(last) ??
    has(facts.openId) ??
    (facts.stops.find((one) => facts.isOver?.(one.id) !== true) ?? facts.stops[0])?.id
  );
}

function focusStop(box: HTMLElement | null, id: string): void {
  if (box === null) {
    return;
  }
  for (const one of box.querySelectorAll('[data-stop]')) {
    if (one instanceof HTMLElement && one.getAttribute('data-stop') === id) {
      one.focus();
      if (typeof one.scrollIntoView === 'function') {
        one.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }
      return;
    }
  }
}

function swallowNextSpaceKeyUp(): () => void {
  const onKeyUp = (event: KeyboardEvent) => {
    if (!isSpace(event.key)) {
      return;
    }
    event.preventDefault();
    window.removeEventListener('keyup', onKeyUp, true);
  };
  window.addEventListener('keyup', onKeyUp, true);
  return () => {
    window.removeEventListener('keyup', onKeyUp, true);
  };
}

interface GridKeysInput {
  readonly ref: RefObject<HTMLDivElement | null>;
  readonly stops: readonly Stop[];
  readonly below: number | undefined;
  readonly space: RefObject<((id: string) => boolean) | undefined>;
  readonly swallow: RefObject<(() => void) | undefined>;
  readonly setLast: (id: string) => void;
}

function useGridKeys(input: GridKeysInput): void {
  const { ref, stops, below, space, swallow, setLast } = input;
  useEffect(() => {
    const box = ref.current;
    if (box === null) {
      return undefined;
    }
    const onFocus = (event: FocusEvent) => {
      const id = stopOf(event.target);
      if (id !== undefined) {
        setLast(id);
      }
    };
    const onKeyDown = (event: KeyboardEvent) => {
      if (isSpace(event.key)) {
        const current = stopOf(event.target);
        if (current === undefined) {
          return;
        }
        const lifted = space.current?.(current) ?? false;
        if (!lifted) {
          return;
        }
        event.preventDefault();
        swallow.current?.();
        swallow.current = swallowNextSpaceKeyUp();
        return;
      }
      if (!isArrow(event.key)) {
        return;
      }
      const current = stopOf(event.target);
      if (current === undefined) {
        return;
      }
      const next = stopAfter(event.key, current, stops, below);
      if (next === undefined) {
        return;
      }
      event.preventDefault();
      focusStop(box, next);
    };
    box.addEventListener('focusin', onFocus);
    box.addEventListener('keydown', onKeyDown);
    return () => {
      box.removeEventListener('focusin', onFocus);
      box.removeEventListener('keydown', onKeyDown);
    };
  }, [ref, stops, below, space, swallow, setLast]);
}

/** One stop for Tab in a grid, and the arrow keys from one stop to the next. */
export function useArrows(facts: ArrowsFacts): Arrows {
  const ref = useRef<HTMLDivElement>(null);
  const [last, setLast] = useState<string>();
  const space = useRef(facts.space);
  const swallow = useRef<(() => void) | undefined>(undefined);
  useEffect(() => {
    space.current = facts.space;
  });
  useEffect(
    () => () => {
      swallow.current?.();
    },
    [swallow],
  );
  useGridKeys({
    ref,
    stops: facts.stops,
    below: facts.below,
    space,
    swallow,
    setLast,
  });
  const chosen = pickTab(facts, last);
  return {
    ref,
    tabIndexFor: (id) => (id === chosen ? 0 : -1),
  };
}
