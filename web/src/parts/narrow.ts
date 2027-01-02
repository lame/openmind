import { useSyncExternalStore } from 'react';

/** Under 48rem, as in the styles. Without the word `width <`, which older browsers do not know here. */
const NARROW = '(max-width: 47.99rem)';

const listen = (onChange: () => void) => {
  const narrow = window.matchMedia(NARROW);
  narrow.addEventListener('change', onChange);
  return () => {
    narrow.removeEventListener('change', onChange);
  };
};

/** Whether the window is as narrow as a phone. For what differs in more than its look. */
export const useIsNarrow = (): boolean =>
  useSyncExternalStore(listen, () => window.matchMedia(NARROW).matches);
