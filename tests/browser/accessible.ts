import { AxeBuilder } from '@axe-core/playwright';
import { expect, type Page } from '@playwright/test';

// The level is WCAG 2.2 AA, and on a phone two things more: what one touches is 44 pixels high and
// wide, and nothing is cut off at 320. See docs/design/11-quality-gates.md,
// "Browsers and accessibility".
const LEVEL = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

/**
 * What axe finds: names, labels, contrast, order of headings, landmarks and more. A button that is
 * busy does nothing, so it may be pale.
 */
async function faults(page: Page): Promise<string[]> {
  const { violations, incomplete } = await new AxeBuilder({ page })
    .withTags(LEVEL)
    .exclude('[aria-busy="true"]')
    .analyze();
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

/** By how many pixels the page, or the dialog over it, is wider than the narrowest phone. */
async function beyondNarrow(page: Page): Promise<number> {
  const size = page.viewportSize();
  await page.setViewportSize({ width: 320, height: size?.height ?? 568 });
  const beyond = await page.evaluate(() =>
    // A dialog scrolls by itself, and the page does not get wider by it.
    [document.documentElement, ...document.querySelectorAll('dialog:modal')]
      .map((one) => one.scrollWidth - one.clientWidth)
      .reduce((most, one) => Math.max(most, one), 0),
  );
  if (size !== null) {
    await page.setViewportSize(size);
  }
  return beyond;
}

/** Says all that is wrong with what is on the screen now, and lets the journey go on. */
export async function checkAccessible(page: Page, screen: string, hasTouch: boolean) {
  for (const colorScheme of ['light', 'dark'] as const) {
    await page.emulateMedia({ colorScheme });
    expect.soft(await faults(page), `${screen}, ${colorScheme}`).toEqual([]);
  }
  await page.emulateMedia({ colorScheme: null });
  if (hasTouch) {
    expect.soft(await tooSmall(page), `${screen}: large enough for a finger`).toEqual([]);
    expect.soft(await beyondNarrow(page), `${screen}: fits a narrow phone`).toBe(0);
  }
}
