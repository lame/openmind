import { test as base, expect, type Locator, type Page } from '@playwright/test';
import { type Cast, makeCast, type Person } from '../worker/journeys/cast.ts';
import { serveForBrowsers } from '../worker/server.ts';
import { checkAccessible, checkSizes } from './accessible.ts';
import { type Hands, keyboard, mouse, touch } from './hands.ts';

/** One page in turn in the hands of each who works there. */
export interface Desk {
  readonly page: Page;
  readonly hands: Hands;
  readonly cast: Cast;
  /** Whoever had the page before is signed out of it. */
  readonly sitsDown: (person: Person, path: string) => Promise<void>;
  readonly check: (screen: string) => Promise<void>;
}

/** Signs in without the screens for it, which have tests of their own. */
const signsIn = async (page: Page, person: Person, url: string): Promise<void> => {
  const [name = '', value = ''] = person.cookie().split(/=(.*)/s);
  await page.context().clearCookies();
  await page.context().addCookies([{ name, value, url, secure: true, httpOnly: true }]);
};

/** What each role finds in the menu. It says at once who may do what. */
const MENUS = {
  client: ['Harbour Yoga', 'Your bookings', 'Prices', 'Your account'],
  front_desk: ['Home', 'Desk', 'Schedule', 'Clients', 'Money', 'Team'],
  instructor: ['Home', 'My day', 'Schedule', 'Team'],
  manager: ['Home', 'Desk', 'Schedule', 'Clients', 'Money', 'Team', 'Marketing', 'Settings'],
  marketer: ['Home', 'My day', 'Schedule', 'Team', 'Marketing'],
} as const;

/** The groups that the tests go to, and the page that each leads to at once. */
const GROUPS = { Clients: 'Clients', Desk: 'Today', Money: 'Sales', Schedule: 'Calendar' };

const menu = (page: Page): Locator =>
  page.getByRole('navigation', { name: 'Main menu', exact: true });

export async function expectMenu(page: Page, role: keyof typeof MENUS): Promise<void> {
  const links = menu(page).locator(role === 'client' ? 'a' : 'a[data-group]');
  // On a phone, some groups stand behind "More" too, with their pages.
  await expect
    .poll(async () => [...new Set(await links.allTextContents())])
    .toEqual([...MENUS[role]]);
}

/** To the first page of a group, or to one of those that fold down from it. */
export async function goTo(
  { page, hands }: Desk,
  group: keyof typeof GROUPS,
  name = GROUPS[group],
): Promise<void> {
  const around = menu(page);
  const more = around.getByRole('button', { name: 'More', exact: true });
  const arrow = around.getByRole('button', { name: `${group}: pages`, exact: true });
  const to = around.getByRole('link', { name: name === GROUPS[group] ? group : name, exact: true });
  await around.locator('a[data-group]').first().waitFor();
  if (!(await to.isVisible()) && !(await arrow.isVisible())) {
    await hands.press(more);
  }
  if (!(await to.isVisible())) {
    await hands.press(arrow);
  }
  await hands.press(to);
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
  await expect(around.locator('a[data-group][aria-current]').first()).toHaveText(group);
}

/** From one part of the settings or of marketing to another, by the list of all. */
export async function toPart({ page, hands }: Desk, hub: string, name: string): Promise<void> {
  const main = page.getByRole('main');
  await hands.press(main.getByRole('link', { name: hub, exact: true }));
  // Beside a part are some of the others too, so first it has to be the list.
  await expect(page.getByRole('heading', { level: 1, name: hub, exact: true })).toBeVisible();
  // On a phone the groups are folded, and the search looks into all of them.
  await hands.type(main.getByRole('searchbox'), name);
  await hands.press(main.getByRole('link', { name, exact: true }));
  await expect(page.getByRole('heading', { level: 1, name, exact: true })).toBeVisible();
}

/** A studio where people with each role work. It is made once for all tests of an engine and size. */
export const test = base.extend<{ hands: Hands; desk: Desk; keys: Desk }, { cast: Cast }>({
  cast: [
    // Playwright reads the names of the fixtures from this pattern.
    async ({}, use) => {
      const server = serveForBrowsers('crates/api/wrangler.jsonc', { TRY_OUT: 'yes' });
      await use(await makeCast(server));
      await server.close();
    },
    { scope: 'worker', timeout: 60_000 },
  ],
  baseURL: async ({ cast }, use) => use(cast.origin),
  hands: async ({ hasTouch }, use) => use(hasTouch ? touch : mouse),
  desk: async ({ page, cast, hands, hasTouch, browserName }, use) =>
    use({
      page,
      hands,
      cast,
      sitsDown: async (person, path) => {
        await signsIn(page, person, cast.origin);
        await page.goto(path);
      },
      check: async (screen) => {
        // Names and colours are alike in all engines, so once for each size is enough. It is what takes longest.
        if (browserName === 'chromium') {
          await checkAccessible(page, screen, hasTouch);
        } else if (hasTouch) {
          await checkSizes(page, screen);
        }
      },
    }),
  // Nobody tabs through a page on a phone, so there it is the finger again.
  keys: async ({ page, desk, hasTouch }, use) =>
    use({ ...desk, hands: hasTouch ? touch : keyboard(page) }),
});
