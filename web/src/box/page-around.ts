import { type FromBox, readToBox, type ToBox } from './messages.ts';

/** The page that has the box in a frame. */
export interface PageAround {
  /** Its address, as the browser vouches for it. `null`: the box is a page of its own. */
  readonly origin: string | null;
  readonly tell: (message: FromBox) => void;
}

type Message = MessageEvent<unknown>;
/** Gives each message to one listener, also those that came before it. */
export type Ear = (listener: (message: Message) => void) => void;

/** A page says hello as soon as the frame is loaded, which can be before anything is drawn. */
export function openEar(window: Window): Ear {
  const early: Message[] = [];
  let hear = (message: Message): void => {
    early.push(message);
  };
  window.addEventListener('message', (message: Message) => {
    hear(message);
  });
  return (listener) => {
    hear = listener;
    early.splice(0).forEach(listener);
  };
}

type Heard = Exclude<ToBox, { type: 'hello' }>;

/**
 * Waits for the first word of the page that has us in a frame. After that, only that page is heard,
 * and only it is told anything.
 */
export function listen(
  { window, hear }: { readonly window: Window; readonly hear: Ear },
  { onHello, onSaid }: { onHello: (page: PageAround) => void; onSaid: (said: Heard) => void },
): void {
  const { parent } = window;
  if (parent === window) {
    onHello({ origin: null, tell: () => undefined });
    return;
  }
  let known: string | undefined;
  hear(({ source, origin, data }) => {
    if (source !== parent || (known !== undefined && origin !== known)) {
      return;
    }
    const said = readToBox(data);
    if (said?.type === 'hello') {
      if (known === undefined) {
        known = origin;
        onHello({
          origin,
          tell: (message) => {
            parent.postMessage(message, origin);
          },
        });
      }
    } else if (said !== undefined && known !== undefined) {
      onSaid(said);
    }
  });
}
