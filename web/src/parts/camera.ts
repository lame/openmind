import { useEffect, useRef, useState } from 'react';
import { usePlatform } from '../platform/platform.ts';

/** What the camera sees, as long as this is on the screen. */
export function useCamera(facing: 'user' | 'environment', size: 'photo' | 'paper') {
  const view = useRef<HTMLVideoElement>(null);
  const [works, setWorks] = useState<boolean>();
  const { camera } = usePlatform();
  useEffect(() => {
    const place = view.current;
    let isGone = false;
    let turnOff: (() => void) | null = null;
    if (place !== null) {
      void camera(place, facing, size).then((opened) => {
        turnOff = opened;
        if (isGone) {
          opened?.();
        } else {
          setWorks(opened !== null);
        }
      });
    }
    return () => {
      isGone = true;
      turnOff?.();
    };
  }, [camera, facing, size]);
  return { view, works };
}

export function useIsOpen() {
  const isOpen = useRef(false);
  useEffect(() => {
    isOpen.current = true;
    return () => {
      isOpen.current = false;
    };
  }, []);
  return isOpen;
}
