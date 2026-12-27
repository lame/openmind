import type { Studio } from '../client.ts';
import type { Wanted } from './steps.ts';

/** The order that a visitor has begun for this, for as long as the tab is open. */
export interface Pending {
  readonly get: () => string | null;
  readonly set: (order: string) => void;
  readonly forget: () => void;
}

const about = (wanted: Wanted): string =>
  wanted.type === 'class'
    ? `${wanted.sessionId} ${wanted.personId ?? ''}`
    : JSON.stringify(wanted.lines);

export function pending({ address, tab }: Studio, wanted: Wanted): Pending {
  const name = `openmind order ${address} ${about(wanted)}`;
  return {
    get: () => tab.getItem(name),
    set: (order) => {
      tab.setItem(name, order);
    },
    forget: () => {
      tab.removeItem(name);
    },
  };
}
