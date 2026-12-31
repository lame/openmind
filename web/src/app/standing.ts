import { useEffect, useRef, useState } from 'react';
import { isPassing, type Outcome } from '../api/client.ts';
import { usePlatform } from '../platform/platform.ts';

/** How often a page that is opened while the studio stands still looks again. A moment under half
 * a minute, so the answer and the next look do not land on the same tick. */
const WAIT = 29_999;
const SPREAD = 10_000;

/**
 * Whether the studio stands still, because the first answer of the instance said so, or because it
 * has not answered since. It asks again about every half minute while that is so.
 */
export function useStandingStill(
  outcome: Outcome<unknown> | undefined,
  again: () => void,
  canAsk: boolean,
): boolean {
  const { chance } = usePlatform();
  const isMoving = outcome?.type === 'problem' && outcome.problem.code === 'moving';
  const isPassingNow = outcome !== undefined && isPassing(outcome);
  const [wasMoving, setWasMoving] = useState(false);
  useEffect(() => {
    if (!isPassingNow) {
      setWasMoving(false);
    } else if (isMoving) {
      setWasMoving(true);
    }
  }, [isMoving, isPassingNow]);
  const latest = useRef(again);
  useEffect(() => {
    latest.current = again;
  });
  const isStanding = isMoving || (wasMoving && isPassingNow);
  useEffect(() => {
    if (!canAsk || !isStanding) {
      return;
    }
    let timer: ReturnType<typeof setTimeout>;
    const wait = () => {
      timer = setTimeout(
        () => {
          latest.current();
          wait();
        },
        WAIT + chance() * SPREAD,
      );
    };
    wait();
    return () => {
      clearTimeout(timer);
    };
  }, [canAsk, isStanding, chance]);
  return isStanding;
}
