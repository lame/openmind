import { useEffect, useRef } from 'react';

const FIRST_WAIT = 2_000;
const LONGEST_WAIT = 60_000;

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
