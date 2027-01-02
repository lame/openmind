import { createContext, useContext } from 'react';
import type { Schemas } from '../api/client.ts';
import type { Lasting } from '../api/send-video.ts';

/** What differs by device, and what a test must be able to replace. */
export interface Platform {
  readonly passkeys: Passkeys;
  /** For one thing that must outlast a visit to another site, in this tab alone. */
  readonly kept: Kept;
  /** For what someone goes on with later, or how they like a page, on this device. */
  readonly lasting: Lasting;
  /** How many seconds a video lasts. `null` if this browser cannot play it. */
  readonly lengthOf: (video: Blob) => Promise<number | null>;
  /** Has the browser ask before the page is closed, until the answer is called. */
  readonly holdPage: () => () => void;
  /** Where this instance lives, such as `https://studio.example`. */
  readonly origin: string;
  /** Goes to a page of another site, or loads one of ours anew. */
  readonly leave: (address: string) => void;
  /** Calls `onChange` when something changed at the studio, until the answer is called. */
  readonly listen: (onChange: () => void) => () => void;
  /** A number from 0 to 1, for what must not happen everywhere at once. */
  readonly chance: () => number;
  /** Puts a text where another app can paste it. Answers whether that worked. */
  readonly copy: (text: string) => Promise<boolean>;
  /** A small copy of a picture. `null` if this device can't make one. */
  readonly shrink: (picture: Blob) => Promise<Blob | null>;
  /** The middle of a picture, or of what the camera shows, as a small square. `null` if it can't. */
  readonly portrait: (from: Blob | HTMLVideoElement) => Promise<Blob | null>;
  /** A whole page of paper, small enough to send. `null` if this device can't read the picture. */
  readonly page: (from: Blob | HTMLVideoElement) => Promise<Blob | null>;
  /** Draws a small copy of a whole picture into a canvas. Leaves it as it was if it can't. */
  readonly sketch: (place: HTMLCanvasElement, picture: Blob) => Promise<void>;
  /** Shows what the camera sees. Answers how to turn it off. `null` if it may not be used. */
  readonly camera: (
    place: HTMLVideoElement,
    facing: 'user' | 'environment',
    size: 'photo' | 'paper',
  ) => Promise<(() => void) | null>;
  /** Saves a QR code, given by its rows of dark dots, as a picture. Answers whether that worked. */
  readonly saveCode: (rows: readonly (readonly boolean[])[], name: string) => Promise<boolean>;
  /** Opens the window of the browser to print the page. */
  readonly print: () => void;
  /** Saves a file for the person, under a name. */
  readonly saveFile: (file: Blob, name: string) => void;
  /** Saves a table for a spreadsheet as a file. */
  readonly saveText: (text: string, name: string) => void;
  readonly timeZone: string;
  /** Puts a form of Stripe in the page. `null` if it cannot be shown. */
  readonly cardForm: (asked: CardFormAsk) => Promise<CardForm | null>;
  readonly now: () => Date;
}

export interface CardFormAsk {
  readonly publicKey: string;
  readonly clientSecret: string;
  readonly place: HTMLElement;
  readonly language: string;
  /** To pay now, or only to save a card. */
  readonly goal: 'pay' | 'save';
  /** Where a bank sends the person back to, if it has to see them. */
  readonly back: string;
  /** Nothing here is real, also not the cards. */
  readonly isTryOut: boolean;
}

export interface CardForm {
  /** `null` once Stripe took what was filled in, or else why not, in words for the person. */
  send(): Promise<string | null>;
  close(): void;
}

export interface Passkeys {
  readonly works: boolean;
  /** `null` when the person closed it, or has none that fits. */
  use(ask: Schemas['PasskeyAsk']): Promise<Schemas['PasskeyProof'] | null>;
  /** Whether the browser can offer one among what it fills in. */
  canOffer(): Promise<boolean>;
  /**
   * Offers one in the field for the email address, without a question. `null` once that is over: by
   * `until`, or because one was asked for in another way.
   */
  offer(ask: Schemas['PasskeyAsk'], until: AbortSignal): Promise<Schemas['PasskeyProof'] | null>;
  /** Tells the device which ones still open this account, so that it offers no removed one. */
  tellKept(site: string, personId: string, ids: readonly string[]): Promise<void>;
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
