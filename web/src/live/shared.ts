import type { Meeting, Shared } from './kit.ts';

/**
 * One thing that everyone in the room shares. Calls `onChange` with it when it comes and after each
 * change. After a failure it is asked for again the next time.
 */
export function sharedIn(
  meeting: Meeting,
  name: string,
  onChange: (store: Shared) => void,
): () => Promise<Shared> {
  let coming: Promise<Shared> | undefined;
  const open = async (): Promise<Shared> => {
    try {
      const store = await meeting.stores.create(name);
      store.subscribe('*', () => {
        onChange(store);
      });
      onChange(store);
      return store;
    } catch (fault) {
      coming = undefined;
      throw fault;
    }
  };
  return () => {
    coming ??= open();
    return coming;
  };
}
