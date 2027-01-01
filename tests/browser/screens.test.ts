import { expect } from '@playwright/test';
import { furnish, type Places } from './furnished.ts';
import { AREAS } from './screens.ts';
import { test as base } from './team.ts';

// Each screen that only the staff open, as the owner finds it in a studio with something in it. What is
// done there is in staff.test.ts. Here each has to be complete, and everybody has to be able to use it.

// A fixture of its own gives these tests a studio of their own. Else what is in it would confuse others.
const test = base.extend<object, { places: Places }>({
  places: [async ({ cast }, use) => use(await furnish(cast)), { scope: 'worker', timeout: 60_000 }],
});

for (const [area, screens] of Object.entries(AREAS)) {
  test(`everybody can use the screens ${area}`, async ({ desk, places, browserName }) => {
    // It measures names, colours and sizes, which the other engines show alike. The journeys run there.
    test.skip(browserName !== 'chromium', 'once for each size is enough');
    const { page, cast, check, sitsDown } = desk;
    await sitsDown(cast.owner, '/today');
    for (const { path, search = '', title, tab } of screens) {
      const address = `${path}${search}`;
      await test.step(address, async () => {
        const filled = Object.entries(places).reduce(
          (one, [name, value]) => one.replaceAll(`$${name}`, value),
          address,
        );
        // Else a part that comes later would be left out.
        await page.goto(filled, { waitUntil: 'networkidle' });
        // An address that leads elsewhere, or to a part that is no longer there, would pass else.
        await expect.soft(page, address).toHaveTitle(`${title} · Harbour Yoga`);
        if (tab !== undefined) {
          const open = page.getByRole('main').locator('[aria-current="page"]');
          await expect.soft(open, address).toHaveText(tab);
        }
        await expect.soft(page.getByRole('heading', { level: 1 }), address).toBeVisible();
        await expect.soft(page.getByRole('alert'), address).toHaveCount(0);
        await check(address);
      });
    }
  });
}
