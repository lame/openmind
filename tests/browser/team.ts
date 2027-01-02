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

const menu = (page: Page, name = 'Main menu'): Locator =>
  page.getByRole('navigation', { name, exact: true });

export async function expectMenu(page: Page, role: keyof typeof MENUS): Promise<void> {
  await expect(menu(page).locator('a')).toHaveText([...MENUS[role]]);
}

/** Lets the menu measure itself, which it does when the page is drawn. */
const drawn = (page: Page): Promise<void> =>
  page.evaluate(
    () =>
      new Promise((done) => {
        requestAnimationFrame(() => {
          requestAnimationFrame(() => {
            done();
          });
        });
      }),
  );

/** Through a menu, in which some links are behind a button where there is no room for all. */
async function follow({ page, hands }: Desk, around: Locator, name: string): Promise<void> {
  // Folded, it is there and not seen.
  await around.locator('a').getByText(name, { exact: true }).waitFor({ state: 'attached' });
  await drawn(page);
  const link = around.getByRole('link', { name, exact: true });
  if (!(await link.isVisible())) {
    await hands.press(around.getByRole('button'));
  }
  await hands.press(link);
  await expect(around.locator('[aria-current]')).toHaveText(name);
}

/** To a group of the menu, and then to one of its pages. */
export async function goTo(desk: Desk, group: string, name?: string): Promise<void> {
  await follow(desk, menu(desk.page), group);
  if (name !== undefined) {
    await follow(desk, menu(desk.page, group), name);
  }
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
