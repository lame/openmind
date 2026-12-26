// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { listen } from './listen.ts';

/** Every connection that was opened, the newest last. */
const opened: Fake[] = [];
class Fake {
  onmessage: ((event: { data: string }) => void) | null = null;
  onclose: (() => void) | null = null;
  readonly address: string;
  isClosed = false;
  constructor(address: URL) {
    this.address = address.href;
    opened.push(this);
  }
  close() {
    this.isClosed = true;
    this.onclose?.();
  }
}

beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('WebSocket', Fake);
  opened.length = 0;
});
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

it('tells of each new number, but not of the first', () => {
  const heard = vi.fn();
  listen(heard, () => 1);
  const [socket] = opened;
  expect(socket?.address).toMatch(/^ws:.*\/api\/v1\/live-updates$/);
  socket?.onmessage?.({ data: '7' });
  expect(heard).toHaveBeenCalledTimes(0);
  socket?.onmessage?.({ data: '8' });
  expect(heard).toHaveBeenCalledTimes(1);
});

it('comes back after a break, and tells only if it missed something', () => {
  const heard = vi.fn();
  listen(heard, () => 1);
  opened[0]?.onmessage?.({ data: '7' });
  opened[0]?.close();
  vi.advanceTimersByTime(1_000);
  opened[1]?.onmessage?.({ data: '7' });
  expect(heard).toHaveBeenCalledTimes(0);
  opened[1]?.close();
  vi.advanceTimersByTime(1_000);
  opened[2]?.onmessage?.({ data: '9' });
  expect(heard).toHaveBeenCalledTimes(1);
});

it('waits longer each time while the studio is away', () => {
  listen(
    () => undefined,
    () => 1,
  );
  for (let tries = 0; tries < 12; tries += 1) {
    opened.at(-1)?.close();
    vi.advanceTimersByTime(60_000);
  }
  expect(opened).toHaveLength(13);
  opened.at(-1)?.close();
  vi.advanceTimersByTime(59_000);
  expect(opened).toHaveLength(13);
});

it('stops for good when asked to', () => {
  const stop = listen(
    () => undefined,
    () => 1,
  );
  stop();
  vi.advanceTimersByTime(120_000);
  expect(opened).toHaveLength(1);
  expect(opened[0]?.isClosed).toBe(true);
});
