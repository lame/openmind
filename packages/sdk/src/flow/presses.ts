import type { ActAnswer, ActInput, ActPath, Outcome } from '../calls.ts';
import type { Studio } from '../client.ts';

/** Whether we can't know if it was done, or are asked to send the same again. */
const isOpen = (outcome: Outcome<unknown>): boolean =>
  outcome.type === 'offline' ||
  (outcome.type === 'problem' &&
    ['service_unavailable', 'unavailable'].includes(outcome.problem.code));

/**
 * Remembers the key of each press whose answer was lost, so that the same press sent again does not
 * book or buy twice.
 */
export function presses(studio: Studio) {
  const open = new Map<string, string>();
  return async <Path extends ActPath>(
    path: Path,
    input: ActInput<Path>,
  ): Promise<Outcome<ActAnswer<Path>>> => {
    const about = `${path} ${JSON.stringify(input)}`;
    const key = open.get(about) ?? crypto.randomUUID();
    open.set(about, key);
    const outcome = await studio.act(path, input, key);
    if (!isOpen(outcome)) {
      open.delete(about);
    }
    return outcome;
  };
}

export type Press = ReturnType<typeof presses>;
