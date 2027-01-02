import { useCallback, useEffect, useRef } from 'react';
import { useApi } from '../../api/context.ts';
import type { Me } from '../../parts/me.ts';
import { usePlatform } from '../../platform/platform.ts';

const MINUTE = 60_000;
/** How often to look whether someone was here. */
const LOOK = 10_000;
const TOUCHES = ['pointerdown', 'keydown', 'wheel'] as const;

/**
 * Tells the server at most once a minute that someone is at the computer, and calls `onLeft` when
 * nobody has been for as long as the studio wants. The server counts from the same moments, and
 * closes the door by itself. This here only clears the screen.
 */
export function useWatch(desk: Me['desk'], onLeft: () => void): void {
  const api = useApi();
  const { now } = usePlatform();
  const minutes = desk?.lock_minutes;
  const since = useRef(0);
  const isAsking = useRef(false);

  const look = useCallback(async () => {
    if (isAsking.current) {
      return;
    }
    isAsking.current = true;
    // Someone may be at work in another tab.
    const outcome = await api.read('/api/v1/me');
    isAsking.current = false;
    if (outcome.type === 'ok') {
      since.current = now().getTime() - MINUTE;
    } else {
      onLeft();
    }
  }, [api, now, onLeft]);

  useEffect(() => {
    if (minutes === undefined) {
      return;
    }
    // So that the first touch on a page is told at once.
    since.current = now().getTime() - MINUTE;
    const passed = () => now().getTime() - since.current;
    const isOver = () => passed() >= minutes * MINUTE;
    const onTouch = () => {
      // After a sleep the first touch may be that of someone else.
      if (isOver()) {
        void look();
      } else if (passed() >= MINUTE) {
        since.current = now().getTime();
        void api.act('/api/v1/auth/desk/stay', {}, crypto.randomUUID());
      }
    };
    const onTime = () => {
      if (isOver()) {
        void look();
      }
    };
    const timer = setInterval(onTime, LOOK);
    document.addEventListener('visibilitychange', onTime);
    for (const touch of TOUCHES) {
      addEventListener(touch, onTouch, { capture: true, passive: true });
    }
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', onTime);
      for (const touch of TOUCHES) {
        removeEventListener(touch, onTouch, { capture: true });
      }
    };
  }, [api, look, minutes, now]);
}
