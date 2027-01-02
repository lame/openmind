// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { foldDown } from './fold-down.ts';

const open = new Set<Element>();

/** What the browser does, and this one does not know yet. */
const popover: Record<string, (this: HTMLElement) => void> = {
  showPopover() {
    open.add(this);
    this.dispatchEvent(new Event('toggle'));
  },
  hidePopover() {
    open.delete(this);
    this.dispatchEvent(new Event('toggle'));
  },
};

beforeEach(() => {
  vi.useFakeTimers();
  for (const [name, value] of Object.entries(popover)) {
    Object.defineProperty(HTMLElement.prototype, name, { value, configurable: true });
  }
});
afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
  open.clear();
  document.body.replaceChildren();
});

function group(looks = true) {
  const around = document.createElement('div');
  around.innerHTML =
    '<a href="#first">Schedule</a><button></button><div><a href="#one">Courses</a><p>Text</p></div>';
  document.body.append(around);
  const [button, list] = [around.querySelector('button'), around.querySelector('div')];
  if (button === null || list === null) {
    throw new Error('It has both.');
  }
  vi.spyOn(list, 'matches').mockImplementation(() => open.has(list));
  const stop = foldDown({ around, button, list, looks });
  const mouse = (type: string, pointerType = 'mouse', clientY = 0) => {
    around.dispatchEvent(new PointerEvent(type, { pointerType, clientY }));
  };
  return { around, button, list, stop, mouse, isOpen: () => open.has(list) };
}

it('opens for a mouse that stands there, and closes when it has gone', () => {
  const { mouse, isOpen } = group();
  mouse('pointerenter');
  vi.advanceTimersByTime(150);
  expect(isOpen()).toBe(false);
  vi.advanceTimersByTime(100);
  expect(isOpen()).toBe(true);
  mouse('pointerleave');
  vi.advanceTimersByTime(100);
  mouse('pointerenter');
  vi.advanceTimersByTime(1000);
  expect(isOpen(), 'it came back in time').toBe(true);
  mouse('pointerleave');
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(false);
});

it('opens nothing for a mouse that goes past or presses, and none for a finger', () => {
  const { mouse, isOpen } = group();
  mouse('pointerenter');
  vi.advanceTimersByTime(60);
  mouse('pointerleave');
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(false);
  mouse('pointerenter');
  mouse('pointerdown');
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(false);
  mouse('pointerenter', 'touch');
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(false);
});

it('opens nothing for a mouse that is still on its way, however slow, until it rests', () => {
  const { mouse, isOpen } = group();
  mouse('pointerenter');
  for (let y = 10; y <= 50; y += 10) {
    vi.advanceTimersByTime(150);
    mouse('pointermove', 'mouse', y);
  }
  expect(isOpen()).toBe(false);
  vi.advanceTimersByTime(150);
  mouse('pointermove', 'mouse', 52);
  vi.advanceTimersByTime(100);
  expect(isOpen(), 'a hand that holds still moves a little').toBe(true);
});

it('stays open after a press on the arrow, in place of closing', () => {
  const { mouse, button, isOpen } = group();
  mouse('pointerenter');
  vi.advanceTimersByTime(1000);
  const press = () => {
    const event = new MouseEvent('click', { cancelable: true });
    button.dispatchEvent(event);
    return event.defaultPrevented;
  };
  expect(press()).toBe(true);
  mouse('pointerleave');
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(true);
  expect(press(), 'the next one is left to the browser, which closes it').toBe(false);
});

it('closes behind a link, and when the keyboard goes on', () => {
  const { around, list, isOpen } = group(false);
  list.showPopover();
  list.querySelector('p')?.click();
  expect(isOpen()).toBe(true);
  list.querySelector('a')?.click();
  expect(isOpen()).toBe(false);
  list.showPopover();
  const leave = (relatedTarget: Element | null) => {
    around.dispatchEvent(new FocusEvent('focusout', { relatedTarget }));
  };
  leave(null);
  leave(list.querySelector('a'));
  expect(isOpen()).toBe(true);
  leave(document.body);
  expect(isOpen()).toBe(false);
});

it('is put under the word where the style can not do it, and does nothing once it is gone', () => {
  const { around, list, mouse, stop, isOpen } = group();
  vi.spyOn(around, 'getBoundingClientRect').mockReturnValue(new DOMRect(40, 10, 80, 44));
  vi.stubGlobal('CSS', { supports: () => false });
  list.showPopover();
  expect(list.style.inset).toBe('54px auto auto 40px');
  vi.unstubAllGlobals();
  list.hidePopover();
  mouse('pointerenter');
  stop();
  vi.advanceTimersByTime(1000);
  expect(isOpen()).toBe(false);
});

it('closes what a mouse opened with Escape, and leaves what is typed alone', () => {
  const { mouse, isOpen } = group();
  const told = vi.fn();
  document.body.addEventListener('keydown', told, { once: true });
  mouse('pointerenter');
  vi.advanceTimersByTime(1000);
  const escape = () =>
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  escape();
  expect(isOpen()).toBe(false);
  expect(told).not.toHaveBeenCalled();
  escape();
  expect(told).toHaveBeenCalledOnce();
});

it('leaves a list open in which the keyboard is', () => {
  const [one, other] = [group(), group()];
  one.list.setAttribute('popover', 'auto');
  one.list.showPopover();
  one.list.querySelector('a')?.focus();
  other.mouse('pointerenter');
  vi.advanceTimersByTime(1000);
  expect(other.isOpen()).toBe(false);
});
