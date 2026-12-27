import type { BoxLook, FromBox, ToBox } from './box-messages.ts';

/** What a page hears of the box. It never says "paid": ask `/api/v1/checkout/check`. */
export type BoxEvent = Exclude<FromBox, { type: 'height' }>;

export interface BoxOptions {
  readonly look?: BoxLook;
  readonly language?: string;
  /** What a screen reader calls the frame. Without it, "Payment". */
  readonly title?: string;
  readonly on: (event: BoxEvent) => void;
}

export interface PaymentBox {
  readonly look: (look: BoxLook) => void;
  readonly language: (language: string) => void;
  /** Takes the box away. Not while it says that it is busy. */
  readonly remove: () => void;
}

const isFields = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === 'object' && value !== null;

type Reader = (said: Readonly<Record<string, unknown>>) => FromBox | undefined;

const READERS: ReadonlyMap<unknown, Reader> = new Map<FromBox['type'], Reader>([
  ['ready', () => ({ v: 1, type: 'ready' })],
  ['look_now', () => ({ v: 1, type: 'look_now' })],
  ['over', () => ({ v: 1, type: 'over' })],
  ['height', ({ px }) => (typeof px === 'number' ? { v: 1, type: 'height', px } : undefined)],
  ['busy', ({ busy }) => (typeof busy === 'boolean' ? { v: 1, type: 'busy', busy } : undefined)],
  [
    'declined',
    ({ tryAgain }) =>
      typeof tryAgain === 'boolean' ? { v: 1, type: 'declined', tryAgain } : undefined,
  ],
  [
    'continue_outside',
    ({ url }) => (typeof url === 'string' ? { v: 1, type: 'continue_outside', url } : undefined),
  ],
]);

/** What the box said, if it is something that this release of the SDK knows. */
export const readFromBox = (message: unknown): FromBox | undefined =>
  isFields(message) && message['v'] === 1 ? READERS.get(message['type'])?.(message) : undefined;

/**
 * Shows our payment box inside `element`, and keeps its height. `url` is that of `box` in the
 * answer of `/api/v1/checkout/start` or `check`.
 */
export function mountPaymentBox(
  element: HTMLElement,
  { url }: { readonly url: string },
  { look, language, title = 'Payment', on }: BoxOptions,
): PaymentBox {
  const page = element.ownerDocument;
  const window = page.defaultView;
  const { origin } = new URL(url);
  const frame = page.createElement('iframe');
  frame.src = url;
  frame.title = title;
  frame.allow = 'payment';
  frame.style.cssText = 'display:block;width:100%;border:0';

  let isOpen = false;
  const tell = (message: ToBox): void => {
    if (isOpen) {
      frame.contentWindow?.postMessage(message, origin);
    }
  };
  let now = { look, language };
  const greet = (): void => {
    isOpen = true;
    tell({ v: 1, type: 'hello' });
    if (now.look !== undefined) {
      tell({ v: 1, type: 'look', look: now.look });
    }
    if (now.language !== undefined) {
      tell({ v: 1, type: 'language', language: now.language });
    }
  };
  const hear = (message: MessageEvent<unknown>): void => {
    if (message.source !== frame.contentWindow || message.origin !== origin) {
      return;
    }
    const said = readFromBox(message.data);
    if (said?.type === 'height') {
      frame.style.height = `${said.px}px`;
    } else if (said !== undefined) {
      on(said);
    }
  };
  frame.addEventListener('load', greet);
  window?.addEventListener('message', hear);
  element.append(frame);

  return {
    look: (next) => {
      now = { ...now, look: next };
      tell({ v: 1, type: 'look', look: next });
    },
    language: (next) => {
      now = { ...now, language: next };
      tell({ v: 1, type: 'language', language: next });
    },
    remove: () => {
      window?.removeEventListener('message', hear);
      frame.remove();
    },
  };
}
