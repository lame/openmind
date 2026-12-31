import type { Around } from './flags.ts';

/** As `crypto.randomUUID` makes it, which older browsers and pages without https do not have. */
export function makeId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const hex = Array.from(bytes, (byte, place) => {
    const marked = { 6: (byte % 16) + 64, 8: (byte % 64) + 128 }[place] ?? byte;
    return marked.toString(16).padStart(2, '0');
  }).join('');
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-');
}

/** What a browser and a server have both. */
export const running: Pick<Around, 'send' | 'now' | 'makeId' | 'after'> = {
  send: globalThis.fetch.bind(globalThis),
  now: () => performance.timeOrigin + performance.now(),
  makeId,
  after: (milliseconds, call, repeats = false) => {
    const timer = repeats ? setInterval(call, milliseconds) : setTimeout(call, milliseconds);
    return () => {
      clearInterval(timer);
    };
  },
};
