/** The mark of links that are folded. */
const FOLDED = 'data-folded';

const lines = (around: HTMLElement): number =>
  new Set([...around.querySelectorAll('a')].map(({ offsetTop }) => offsetTop)).size;

/**
 * Folds the links in `list` away behind `button` when they would fill more than `most` lines, and unfolds them where
 * there is room. It measures, so a longer language, larger letters or one more link need nothing
 * here. Answers how to stop.
 */
export function foldLinks(
  around: HTMLElement,
  button: HTMLElement,
  list: HTMLElement,
  most: number,
): () => void {
  // An older browser shows all lines, as it cannot open a list over the page by itself.
  if (!('popover' in HTMLElement.prototype)) {
    return () => undefined;
  }
  let [width, height] = [0, 0];
  const isFolded = () => around.hasAttribute(FOLDED);
  const fit = () => {
    const had = document.activeElement;
    if (isFolded() && list.matches(':popover-open')) {
      list.hidePopover();
    }
    around.removeAttribute(FOLDED);
    list.removeAttribute('popover');
    button.hidden = true;
    if (lines(around) > most) {
      around.setAttribute(FOLDED, '');
      list.setAttribute('popover', 'auto');
      button.hidden = false;
    }
    [width, height] = [around.clientWidth, button.offsetHeight];
    keepFocus(had);
  };
  /** Whoever stood on what is gone now stands on what took its place. */
  const keepFocus = (had: Element | null) => {
    const link = had === button ? list.querySelector('a') : had;
    if (had === button || list.contains(had)) {
      const next = isFolded() ? button : link;
      if (next instanceof HTMLElement) {
        next.focus();
      }
    }
  };
  const sizes = new ResizeObserver(() => {
    // Folded links can only fit again where it got wider, or the letters smaller. Else it would
    // measure at each step.
    if (!isFolded() || around.clientWidth > width || button.offsetHeight !== height) {
      fit();
    } else {
      width = around.clientWidth;
    }
  });
  const links = new MutationObserver(fit);
  const onClick = ({ target }: Event) => {
    if (isFolded() && target instanceof Element && target.closest('a') !== null) {
      list.hidePopover();
    }
  };
  fit();
  sizes.observe(around);
  sizes.observe(button);
  links.observe(list, { childList: true, characterData: true, subtree: true });
  list.addEventListener('click', onClick);
  return () => {
    sizes.disconnect();
    links.disconnect();
    list.removeEventListener('click', onClick);
  };
}
