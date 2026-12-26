import { useEffect, useRef } from 'react';

const FIRST_WAIT = 2_000;
const LONGEST_WAIT = 60_000;
/** A browser fires at once what should wait longer than it can count. */
const LONGEST_TIMER = 2 ** 31;

/** Reads again at one moment, if that is still to come. */
export function useAgainAt(
  at: string | null | undefined,
  now: () => Date,
  again: () => void,
): void {
  const latest = useRef({ now, again });
  useEffect(() => {
    latest.current = { now, again };
  });
  useEffect(() => {
    // A second later, because the server's clock decides.
    const wait = at == null ? Number.NaN : Date.parse(at) - latest.current.now().getTime() + 1_000;
    if (!(wait > 0 && wait < LONGEST_TIMER)) {
      return;
    }
    const timer = setTimeout(() => {
      latest.current.again();
    }, wait);
    return () => {
      clearTimeout(timer);
    };
  }, [at]);
}

/**
 * Reads again after a while, and then after twice as long, for as long as something is under way.
 * The waits are short again when it comes to another `step`.
 */
export function useAgainWhile(isUnderWay: boolean, again: () => void, step = ''): void {
  const latest = useRef(again);
  useEffect(() => {
    latest.current = again;
  });
  useEffect(() => {
    if (!isUnderWay) {
      return;
    }
    let timer: ReturnType<typeof setTimeout>;
    const wait = (time: number) => {
      timer = setTimeout(() => {
        latest.current();
        wait(Math.min(time * 2, LONGEST_WAIT));
      }, time);
    };
    wait(FIRST_WAIT);
    return () => {
      clearTimeout(timer);
    };
  }, [isUnderWay, step]);
}
