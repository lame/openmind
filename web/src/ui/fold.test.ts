// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { foldLinks } from './fold.ts';

let isWide = false;
let onSize: () => void = () => undefined;
let hidden = 0;

beforeEach(() => {
  hidden = 0;
  vi.stubGlobal(
    'ResizeObserver',
    class {
      constructor(told: () => void) {
        onSize = told;
      }
      observe() {
        return undefined;
      }
      disconnect() {
        return undefined;
      }
    },
  );
  for (const [name, value] of Object.entries({
    popover: null,
    hidePopover: () => {
      hidden += 1;
    },
  })) {
    Object.defineProperty(HTMLElement.prototype, name, { value, configurable: true });
  }
  // Each link has a line of its own, unless all have room beside each other.
  vi.spyOn(HTMLElement.prototype, 'offsetTop', 'get').mockImplementation(function (
    this: HTMLElement,
  ) {
    return isWide ? 0 : [...(this.parentElement?.children ?? [])].indexOf(this);
  });
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(() =>
    isWide ? 1000 : 300,
  );
});
afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

function nav(count: number) {
  const around = document.createElement('nav');
  const [button, list] = [document.createElement('button'), document.createElement('div')];
  list.append(
    ...Array.from({ length: count }, () =>
      Object.assign(document.createElement('a'), { href: '#a' }),
    ),
  );
  around.append(button, list);
  document.body.append(around);
  return { around, button, list, stop: foldLinks(around, button, list, 2) };
}

it('folds the links that would fill three lines, and unfolds them where there is room', () => {
  isWide = false;
  const { around, button, list, stop } = nav(3);
  expect(button.hidden).toBe(false);
  expect(around.hasAttribute('data-folded')).toBe(true);
  expect(list.getAttribute('popover')).toBe('auto');
  list.querySelector('a')?.click();
  expect(hidden).toBe(1);
  button.focus();
  isWide = true;
  onSize();
  expect(document.activeElement).toBe(list.firstChild);
  expect(around.hasAttribute('data-folded')).toBe(false);
  expect(list.hasAttribute('popover')).toBe(false);
  expect(button.hidden).toBe(true);
  stop();
});

it('leaves two lines as they are, until one more link comes', async () => {
  isWide = false;
  const { around, list, stop } = nav(2);
  expect(around.hasAttribute('data-folded')).toBe(false);
  list.append(document.createElement('a'));
  await vi.waitFor(() => {
    expect(around.hasAttribute('data-folded')).toBe(true);
  });
  stop();
});
