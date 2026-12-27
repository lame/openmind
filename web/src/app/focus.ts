/** Puts the keyboard, and what a screen reader reads next, on something that is no control. */
function goTo(place: HTMLElement, options?: FocusOptions): void {
  if (!place.hasAttribute('tabindex')) {
    place.setAttribute('tabindex', '-1');
  }
  place.focus(options);
}

/** To the title of a page, or to the page where it has none. */
export function toPage(main: HTMLElement): void {
  goTo(main.querySelector('h1') ?? main);
}

/**
 * Called with each page that comes on the screen. The first one leaves the focus where the browser
 * has it. The others take it, or it would stay on the link in the menu and nobody would hear that
 * the page is another. A page that already has it, keeps it.
 */
export function pageTaker(): (main: HTMLElement | null) => void {
  let last: HTMLElement | undefined;
  return (main) => {
    if (main === null || main === last) {
      return;
    }
    const isFirst = last === undefined;
    last = main;
    if (!isFirst && !main.contains(document.activeElement)) {
      toPage(main);
    }
  };
}

/** Everything around it, from the inside out, up to the page. */
function around(field: Element): HTMLElement[] {
  const all: HTMLElement[] = [];
  let place = field.parentElement;
  while (place !== null) {
    all.push(place);
    place = place.parentElement;
  }
  const main = all.findIndex((one) => one.localName === 'main');
  // What is outside of every page is not worth reading aloud as a whole.
  return main === -1 ? [] : all.slice(0, main + 1);
}

const isShown = (one: Element): boolean => one.isConnected && one.closest('[hidden]') === null;

/**
 * What has the focus can leave the screen: a button that made way for the next step, a row that was
 * removed, a part that is hidden now. The browser then starts again at the top of the page. This puts
 * the focus on what was around it and is still there.
 */
export function keepFocus(page: Document): () => void {
  let last: { readonly field: Element; readonly places: readonly HTMLElement[] } | undefined;
  const onFocus = ({ target }: FocusEvent) => {
    last = target instanceof Element ? { field: target, places: around(target) } : undefined;
  };
  const onBlur = ({ target }: FocusEvent) => {
    // Only once it is clear whether it left the screen, or the person left it.
    queueMicrotask(() => {
      if (last?.field === target && isShown(last.field) && page.activeElement !== target) {
        last = undefined;
      }
    });
  };
  const watcher = new MutationObserver(() => {
    const at = page.activeElement;
    // What is hidden keeps the focus until the browser draws again.
    if (last === undefined || isShown(last.field) || (at !== page.body && at !== last.field)) {
      return;
    }
    const place = last.places.find(isShown);
    last = undefined;
    if (place !== undefined) {
      goTo(place, { preventScroll: true });
    }
  });
  page.addEventListener('focusin', onFocus);
  page.addEventListener('focusout', onBlur);
  watcher.observe(page.body, { childList: true, subtree: true, attributeFilter: ['hidden'] });
  return () => {
    page.removeEventListener('focusin', onFocus);
    page.removeEventListener('focusout', onBlur);
    watcher.disconnect();
  };
}
