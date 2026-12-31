import { createContext, useContext } from 'react';

export interface Moved {
  readonly address: string;
  /** The same page there. `null` if the address is one that we may not follow. */
  readonly place: string | null;
}

/** The address that the old instance said this studio moved to, once any answer says it. */
export const MovedTo = createContext<Moved | null>(null);

export const useMoved = (): Moved | null => useContext(MovedTo);
