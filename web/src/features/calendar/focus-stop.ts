/** Gives the focus to the stop with this id, or to the grid when there is none. */
export function focusStop(id: string): void {
  for (const one of document.querySelectorAll('[data-stop]')) {
    if (one instanceof HTMLElement && one.getAttribute('data-stop') === id) {
      one.focus();
      if (typeof one.scrollIntoView === 'function') {
        one.scrollIntoView({ block: 'nearest', inline: 'nearest' });
      }
      return;
    }
  }
  const grid = document.querySelector('[data-grid-box]');
  if (grid instanceof HTMLElement) {
    grid.focus();
  }
}
