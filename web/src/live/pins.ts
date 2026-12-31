import { quietly } from './held.ts';
import { type Meeting, textOf } from './kit.ts';

/** The kit lets everyone pin a message for the whole room, and has no setting for it. */
export function withoutPins({ chat }: Meeting): void {
  const refuse = () => Promise.resolve();
  chat.pin = refuse;
  chat.unpin = refuse;
  quietly(async () => {
    await customElements.whenDefined('rtk-message-view');
    const prototype: unknown = customElements.get('rtk-message-view')?.prototype;
    if (typeof prototype !== 'object' || prototype === null) {
      return;
    }
    const own = Object.getOwnPropertyDescriptor(prototype, 'actions');
    const set: unknown = own === undefined ? undefined : Reflect.get(own, 'set');
    if (typeof set !== 'function') {
      return;
    }
    Object.defineProperty(prototype, 'actions', {
      ...own,
      set(this: unknown, all: unknown) {
        const kept = Array.isArray(all)
          ? all.filter((action: unknown) => textOf(action, 'id') !== 'pin_message')
          : all;
        Reflect.apply(set, this, [kept]);
      },
    });
  });
}

/**
 * The kit heads the chat with a row of pinned messages, also when there are none. The row makes its
 * inside as it starts, which is the one moment at which we get hold of it.
 */
export function hideEmptyPins({ chat }: Meeting, now: () => Date): void {
  const rows = new Set<HTMLElement>();
  const look = () => {
    quietly(async () => {
      const timestamp = now().getTime();
      const pins = await chat.fetchPinnedMessages({ timestamp, limit: 1, direction: 'before' });
      for (const row of rows) {
        row.style.display = pins.length > 0 ? '' : 'none';
      }
    });
  };
  quietly(async () => {
    await customElements.whenDefined('rtk-pinned-message-selector');
    Object.defineProperty(
      customElements.get('rtk-pinned-message-selector')?.prototype,
      'attachShadow',
      {
        configurable: true,
        value(this: HTMLElement, options: ShadowRootInit) {
          rows.add(this);
          // An element may not change itself while it is being made.
          queueMicrotask(look);
          return Element.prototype.attachShadow.call(this, options);
        },
      },
    );
  });
  chat.on('pinMessage', look);
  chat.on('unpinMessage', look);
}
