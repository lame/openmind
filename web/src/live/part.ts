import { useSyncExternalStore } from 'react';
import type { Held } from './held.ts';
import type { InRoom } from './room.ts';

export interface PartFacts {
  readonly room: InRoom;
  /** The element of ours that this is drawn in. */
  readonly host: HTMLElement;
  /** How large the kit wants a button. */
  readonly size: string | undefined;
}

export const useHeld = <T>(one: Held<T>): T => useSyncExternalStore(one.listen, one.now);
