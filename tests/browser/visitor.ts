import type { Page } from '@playwright/test';
import { checkAccessible } from './accessible.ts';
import type { Hands } from './hands.ts';
import type { Studio } from './studio.ts';

export const button = (page: Page, name: string | RegExp) => page.getByRole('button', { name });

/** Someone in front of a page. */
export interface Visitor {
  readonly page: Page;
  readonly hands: Hands;
  readonly studio: Studio;
  readonly email: string;
  readonly check: (screen: string) => Promise<void>;
}

export const visitor = (
  given: { page: Page; studio: Studio; hasTouch: boolean },
  hands: Hands,
  email: string,
): Visitor => ({
  ...given,
  hands,
  email,
  check: (screen) => checkAccessible(given.page, screen, given.hasTouch),
});
