import { afterEach, expect } from 'vitest';

// Whoever speaks to their device says what they see. So what a button is called for those who listen has
// to hold what stands on it (WCAG 2.5.3). Every screen that any test draws is looked at.

const wordsOf = (text: string): string =>
  text
    .toLowerCase()
    .replaceAll(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();

const wrong = new Set<string>();

function look(): void {
  for (const one of document.querySelectorAll('button[aria-label], a[aria-label]')) {
    const said = one.getAttribute('aria-label') ?? '';
    const seen = one.textContent;
    if (!` ${wordsOf(said)} `.includes(` ${wordsOf(seen)} `) && wordsOf(seen) !== '') {
      wrong.add(`"${seen}" is called "${said}"`);
    }
  }
}

if (typeof document !== 'undefined') {
  new MutationObserver(look).observe(document, {
    subtree: true,
    childList: true,
    characterData: true,
    attributeFilter: ['aria-label'],
  });
  afterEach(() => {
    const found = [...wrong];
    wrong.clear();
    expect(found).toEqual([]);
  });
}
