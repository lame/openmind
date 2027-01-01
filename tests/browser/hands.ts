import { expect, type Locator, type Page } from '@playwright/test';

/** How someone uses a page. Each way has to lead through the same journey. */
export interface Hands {
  readonly press: (control: Locator) => Promise<void>;
  /** In place of what is there. */
  readonly type: (field: Locator, text: string) => Promise<void>;
}

export const mouse: Hands = {
  press: (control) => control.click(),
  type: (field, text) => field.fill(text),
};

export const touch: Hands = {
  press: (control) => control.tap(),
  type: async (field, text) => {
    await field.tap();
    await field.fill(text);
  },
};

/** More stops than any of our pages has before what one wants. */
const MOST_STOPS = 60;

/** The line or shadow around something, and nothing where there is none. */
const markOf = (control: Locator) =>
  control.evaluate((one) => {
    const { outlineStyle, outlineWidth, outlineColor, boxShadow } = getComputedStyle(one);
    const line = Number.parseFloat(outlineWidth) >= 1 && outlineStyle !== 'none';
    return [line ? `${outlineWidth} ${outlineColor}` : '', boxShadow === 'none' ? '' : boxShadow]
      .join(' ')
      .trim();
  });

/** Its middle is on the screen, with nothing over it. */
const isInView = (control: Locator) =>
  control.evaluate((one) => {
    const { x, y, width, height } = one.getBoundingClientRect();
    return one.contains(document.elementFromPoint(x + width / 2, y + height / 2));
  });

/**
 * The way from where the keyboard is now, as a person goes it. Past the end of a page, Firefox goes on
 * to its own buttons, so only going back leads to what stands before.
 */
const wayTo = (control: Locator): Promise<'Tab' | 'Shift+Tab'> =>
  control.evaluate((one) => {
    const at = document.activeElement ?? document.body;
    const isBefore = one.compareDocumentPosition(at) & Node.DOCUMENT_POSITION_FOLLOWING;
    return isBefore === 0 ? 'Tab' : 'Shift+Tab';
  });

/** Nothing but Tab, there and back, letters and Enter. */
export function keyboard(page: Page): Hands {
  const goTo = async (control: Locator): Promise<void> => {
    await control.waitFor();
    const isThere = () => control.evaluate((one) => one === document.activeElement);
    const before = (await isThere()) ? '' : await markOf(control);
    const way = await wayTo(control);
    for (let stops = 0; stops < MOST_STOPS && !(await isThere()); stops += 1) {
      await page.keyboard.press(way);
    }
    await expect(control, 'Tab leads there').toBeFocused();
    const mark = await markOf(control);
    expect(mark, 'the keyboard leaves a mark').not.toBe('');
    expect(mark, 'the mark is there only now').not.toBe(before);
    // Safari's engine scrolls there a moment later.
    await expect.poll(() => isInView(control), 'one sees where the keyboard is').toBe(true);
  };
  return {
    press: async (control) => {
      await goTo(control);
      await page.keyboard.press('Enter');
    },
    type: async (field, text) => {
      await goTo(field);
      await page.keyboard.press('ControlOrMeta+A');
      await page.keyboard.type(text);
    },
  };
}
