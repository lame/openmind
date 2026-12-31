/** Something that changes, for whoever draws it. The meeting kit tells us, not React. */
export interface Held<T> {
  readonly now: () => T;
  readonly tell: (next: T) => void;
  /** Calls `onChange` after each change, until the answer is called. */
  readonly listen: (onChange: () => void) => () => void;
}

export function held<T>(first: T): Held<T> {
  let value = first;
  const ears = new Set<() => void>();
  return {
    now: () => value,
    tell: (next) => {
      if (Object.is(next, value)) {
        return;
      }
      value = next;
      for (const hear of [...ears]) {
        hear();
      }
    },
    listen: (onChange) => {
      ears.add(onChange);
      return () => {
        ears.delete(onChange);
      };
    },
  };
}

/** For what may fail with no harm, and has no one to tell. */
export const quietly = (step: () => unknown): void => {
  void (async () => {
    try {
      await step();
    } catch {
      // It only made something nicer.
    }
  })();
};
