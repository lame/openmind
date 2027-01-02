import { useCallback, useSyncExternalStore } from 'react';

/** Under 48rem, as in the styles. Without the word `width <`, which older browsers do not know here. */
const NARROW = '(max-width: 47.99rem)';

/** Whether a media query holds now, and again when it changes. */
export function useMedia(query: string): boolean {
  const listen = useCallback(
    (onChange: () => void) => {
      const media = window.matchMedia(query);
      media.addEventListener('change', onChange);
      return () => {
        media.removeEventListener('change', onChange);
      };
    },
    [query],
  );
  return useSyncExternalStore(listen, () => window.matchMedia(query).matches);
}

/** Whether the window is as narrow as a phone. For what differs in more than its look. */
export const useIsNarrow = (): boolean => useMedia(NARROW);
