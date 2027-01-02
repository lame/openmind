import { AxeBuilder } from '@axe-core/playwright';
import { expect, type Page } from '@playwright/test';

// The level is WCAG 2.2 AA, and on a phone two things more: what one touches is 44 pixels high and
// wide, and nothing is cut off at 320. See docs/design/11-quality-gates.md,
// "Browsers and accessibility".
const LEVEL = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];
const COLOURS = ['color-contrast', 'link-in-text-block'];

/**
 * A wide table has a shade at its edges, and what does not fit is cut off. Neither lets axe tell the
 * colour behind a text, which is that of the page. The same goes for a dialog that is longer than the
 * screen.
 */
function spreadOut(isSpread: boolean): void {
  const give = (one: HTMLElement | null, name: string, value: string) =>
    one?.style.setProperty(name, isSpread ? value : '');
  const dialog = document.querySelector<HTMLElement>('dialog:modal');
  give(dialog, 'max-height', 'none');
  give(dialog, 'overflow', 'visible');
  // It lies over all of the page, which axe cannot see: a long list behind it seemed to cover it.
  give(dialog, 'z-index', '9999');
  for (const table of document.querySelectorAll('table')) {
    give(table.parentElement, 'background-image', 'none');
    give(table.parentElement, 'overflow', 'visible');
  }
}

/** What scrolls under a head that stays goes back to its start, so that no text is half under it. */
function toStart(isSpread: boolean): void {
  for (const one of document.querySelectorAll<HTMLElement>('main [role="group"], main aside')) {
    const { wasAt } = one.dataset;
    if (isSpread) {
      one.dataset['wasAt'] = String(one.scrollTop);
      one.scrollTop = 0;
    } else if (wasAt !== undefined) {
      one.scrollTop = Number(wasAt);
      delete one.dataset['wasAt'];
    }
  }
}

/**
 * What axe finds: names, labels, contrast, order of headings, landmarks and more. A button that is
 * busy does nothing, so it may be pale.
 */
async function faults(page: Page, about: 'names' | 'colours'): Promise<string[]> {
  const axe = new AxeBuilder({ page }).exclude('[aria-busy="true"]');
  const isOfColours = about === 'colours';
  await page.evaluate(spreadOut, isOfColours);
  await page.evaluate(toStart, isOfColours);
  const { violations, incomplete } = await (isOfColours
    ? axe.withRules(COLOURS)
    : axe.withTags(LEVEL).disableRules(COLOURS)
  ).analyze();
  await page.evaluate(spreadOut, false);
  await page.evaluate(toStart, false);
  // Where it can't tell the colour behind a text, somebody has to look.
  const unsure = incomplete.filter(({ id }) => id === 'color-contrast');
  return [...violations, ...unsure].flatMap(({ id, nodes }) =>
    nodes.map(({ target, failureSummary }) => `${id}: ${target.join(' ')}\n${failureSummary}`),
  );
}

/** What is too small for a finger. A link in the middle of a sentence may be. */
const tooSmall = (page: Page): Promise<string[]> =>
  page.evaluate(() => {
    const LEAST = 44;
    const isInText = (one: Element) =>
      getComputedStyle(one).display === 'inline' &&
      [...(one.parentElement?.childNodes ?? [])].some(
        (beside) => beside.nodeType === Node.TEXT_NODE && beside.textContent?.trim() !== '',
      );
    const touched = (one: Element) =>
      one.matches('[type="checkbox"], [type="radio"]') ? (one.closest('label') ?? one) : one;
    const around = document.querySelector('dialog:modal') ?? document;
    return (
      [...around.querySelectorAll('a[href], button, input, select, textarea, summary')]
        .filter((one) => one.checkVisibility() && !isInText(one))
        // The way past the menu is cut off until the keyboard is on it.
        .filter((one) => getComputedStyle(one).clipPath === 'none')
        .map((one) => ({ one, box: touched(one).getBoundingClientRect() }))
        .filter(({ box }) => box.width < LEAST || box.height < LEAST)
        .map(({ one, box }) => {
          const size = `${Math.round(box.width)} × ${Math.round(box.height)}`;
          return `${size}: ${one.outerHTML.slice(0, 160)}`;
        })
    );
  });

/** What makes the page, or the dialog over it, wider than the narrowest phone. */
async function beyondNarrow(page: Page): Promise<string[]> {
  const size = page.viewportSize();
  await page.setViewportSize({ width: 320, height: size?.height ?? 568 });
  const beyond = await page.evaluate(() =>
    // A dialog scrolls by itself, and the page does not get wider by it.
    [document.documentElement, ...document.querySelectorAll('dialog:modal')]
      .filter((one) => one.scrollWidth > one.clientWidth)
      .flatMap((around) => {
        const edge = around.getBoundingClientRect().left + around.clientWidth;
        const wide = [...around.querySelectorAll('*')].filter(
          (one) =>
            one.getBoundingClientRect().right > edge || one.scrollWidth > one.clientWidth + 1,
        );
        const by = `${around.scrollWidth - around.clientWidth} too wide`;
        return [by, ...wide.slice(0, 20).map((one) => one.outerHTML.slice(0, 160))];
      }),
  );
  if (size !== null) {
    await page.setViewportSize(size);
  }
  return beyond;
}

/** Says all that is wrong with what is on the screen now, and lets the journey go on. */
export async function checkAccessible(page: Page, screen: string, hasTouch: boolean) {
  await page.emulateMedia({ colorScheme: 'light' });
  expect.soft(await faults(page, 'names'), screen).toEqual([]);
  expect.soft(await faults(page, 'colours'), `${screen}, light`).toEqual([]);
  // Names, headings and sizes are the same in the dark.
  await page.emulateMedia({ colorScheme: 'dark' });
  expect.soft(await faults(page, 'colours'), `${screen}, dark`).toEqual([]);
  await page.emulateMedia({ colorScheme: null });
  if (hasTouch) {
    await checkSizes(page, screen);
  }
}

/** What differs most from engine to engine: how large a phone draws things. */
export async function checkSizes(page: Page, screen: string) {
  expect.soft(await tooSmall(page), `${screen}: large enough for a finger`).toEqual([]);
  expect.soft(await beyondNarrow(page), `${screen}: fits a narrow phone`).toEqual([]);
}
