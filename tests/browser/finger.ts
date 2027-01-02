import type { CDPSession, Page } from '@playwright/test';

/** A real finger, as the browser takes it from the screen. */
export async function fingerOn(page: Page) {
  const client: CDPSession = await page.context().newCDPSession(page);
  const send = (type: 'touchStart' | 'touchMove' | 'touchEnd', x = 0, y = 0) =>
    client.send('Input.dispatchTouchEvent', {
      type,
      touchPoints: type === 'touchEnd' ? [] : [{ x, y }],
    });
  return {
    down: (x: number, y: number) => send('touchStart', x, y),
    up: () => send('touchEnd'),
    slide: async (x: number, from: number, to: number) => {
      for (let step = 1; step <= 10; step += 1) {
        await send('touchMove', x, from + ((to - from) * step) / 10);
        await page.waitForTimeout(20);
      }
    },
  };
}
