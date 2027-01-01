import { expect, type Locator, type Page } from '@playwright/test';

/** How someone uses a page. Each way has to lead through the same journey. */
export interface Hands {
  readonly press: (control: Locator) => Promise<void>;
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

/** What someone who uses the keyboard alone sees of where they are. */
const standing = (control: Locator) =>
  control.evaluate((one) => {
    const { outlineStyle, outlineWidth, boxShadow } = getComputedStyle(one);
    const { top, bottom, left, right } = one.getBoundingClientRect();
    return {
      isMarked:
        (outlineStyle !== 'none' && Number.parseFloat(outlineWidth) >= 1) || boxShadow !== 'none',
      isInView: bottom > 0 && right > 0 && top < innerHeight && left < innerWidth,
    };
  });

/** Nothing but Tab, letters, Enter and the space bar. */
export function keyboard(page: Page): Hands {
  const goTo = async (control: Locator): Promise<void> => {
    await control.waitFor();
    const isThere = () => control.evaluate((one) => one === document.activeElement);
    for (let stops = 0; stops < MOST_STOPS && !(await isThere()); stops += 1) {
      await page.keyboard.press('Tab');
    }
    await expect(control, 'Tab leads there').toBeFocused();
    expect(await standing(control), 'one sees where the keyboard is').toEqual({
      isMarked: true,
      isInView: true,
    });
  };
  return {
    press: async (control) => {
      await goTo(control);
      await page.keyboard.press('Enter');
    },
    type: async (field, text) => {
      await goTo(field);
      await page.keyboard.type(text);
    },
  };
}
