// What a browser hides until its button is pressed. The document of the tests has neither.
const OPEN = 'data-open';

if (typeof document !== 'undefined') {
  const look = document.createElement('style');
  look.textContent = `[popover]:not([${OPEN}]) { display: none; }`;
  document.head.append(look);
  document.addEventListener('click', ({ target }) => {
    if (target instanceof Element && target.closest('a') !== null) {
      target.closest(`[${OPEN}]`)?.removeAttribute(OPEN);
    }
    const button = target instanceof Element ? target.closest('[popovertarget]') : null;
    const id = button?.getAttribute('popovertarget');
    if (id != null) {
      document.getElementById(id)?.toggleAttribute(OPEN);
    }
  });
}
