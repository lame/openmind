const FIRST_WAIT = 1_000;
const LONGEST_WAIT = 60_000;

/** Keeps a connection to the studio, which sends the number of the newest event. After a break it
 * comes back by itself, each time a little later, and knows from the number whether it missed any. */
export function listen(onChange: () => void, chance: () => number): () => void {
  const address = new URL('/api/v1/live-updates', window.location.href);
  address.protocol = address.protocol === 'https:' ? 'wss:' : 'ws:';
  let last: unknown;
  let wait = FIRST_WAIT;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let socket: WebSocket | undefined;

  const open = () => {
    socket = new WebSocket(address);
    socket.onmessage = ({ data }: MessageEvent<unknown>) => {
      wait = FIRST_WAIT;
      if (last !== undefined && data !== last) {
        onChange();
      }
      last = data;
    };
    socket.onclose = () => {
      // Not all at the same moment, when it was the studio that went away.
      timer = setTimeout(open, wait * (0.5 + chance() / 2));
      wait = Math.min(wait * 2, LONGEST_WAIT);
    };
  };
  open();
  return () => {
    clearTimeout(timer);
    if (socket !== undefined) {
      socket.onclose = null;
      socket.close();
    }
  };
}
