import { createContext, useContext } from 'react';
import type { Schemas } from '../api/client.ts';

/** What differs by device, and what a test must be able to replace. */
export interface Platform {
  readonly passkeys: Passkeys;
  /** For one thing that must outlast a visit to another site, in this tab alone. */
  readonly kept: Kept;
  /** Where this instance lives, such as `https://studio.example`. */
  readonly origin: string;
  /** Goes to a page of another site. */
  readonly leave: (address: string) => void;
  /** Calls `onChange` when something changed at the studio, until the answer is called. */
  readonly listen: (onChange: () => void) => () => void;
  /** A number from 0 to 1, for what must not happen everywhere at once. */
  readonly chance: () => number;
  /** Puts a text where another app can paste it. Answers whether that worked. */
  readonly copy: (text: string) => Promise<boolean>;
  /** A small copy of a picture. `null` if this device can't make one. */
  readonly shrink: (picture: Blob) => Promise<Blob | null>;
  /** Saves a QR code, given by its rows of dark dots, as a picture. Answers whether that worked. */
  readonly saveCode: (rows: readonly (readonly boolean[])[], name: string) => Promise<boolean>;
  readonly timeZone: string;
  readonly now: () => Date;
}

export interface Passkeys {
  readonly works: boolean;
  /** `null` when the person closed it, or has none that fits. */
  use(ask: Schemas['PasskeyAsk']): Promise<Schemas['PasskeyProof'] | null>;
  make(started: Schemas['PasskeyStarted']): Promise<NewPasskey | null>;
}

export type NewPasskey = Pick<
  Schemas['FinishPasskey'],
  'client_data' | 'authenticator_data' | 'public_key'
>;

export interface Kept {
  put(name: string, text: string): void;
  /** It can be taken once. */
  take(name: string): string | null;
}

const Device = createContext<Platform | null>(null);

export const PlatformProvider = Device.Provider;

export function usePlatform(): Platform {
  const platform = useContext(Device);
  if (platform === null) {
    throw new Error('usePlatform outside of PlatformProvider');
  }
  return platform;
}
