/// <reference lib="dom" />
/// <reference lib="dom.iterable" />
// These run inside of the page, as text. So they know nothing but each other and the page.
import type { Around, Shown, Spot } from './browser.ts';

function placeOf(element: Element): string {
  const parts: string[] = [];
  for (let at: Element | null = element; at !== null && parts.length < 4; at = at.parentElement) {
    // A form gives its field of this name for `form.id`.
    const id = at.getAttribute('id') ?? '';
    if (id !== '') {
      parts.unshift(`#${id}`);
      break;
    }
    const [name] = at.classList;
    parts.unshift(at.localName + (name === undefined ? '' : `.${name}`));
  }
  return parts.join(' > ');
}

/** Crossed out, or not on the screen. */
function isPassed(element: Element): boolean {
  return (
    element.matches('script, style, noscript, template, s, del, strike') ||
    !element.checkVisibility() ||
    getComputedStyle(element).textDecorationLine.includes('line-through')
  );
}

/** Texts beside each other are one, because a page may be put together from small pieces. */
function wordsIn(element: Element): string {
  if (isPassed(element)) {
    return ' ';
  }
  const parts = [...element.childNodes].map((node) =>
    node instanceof Element ? ` ${wordsIn(node)} ` : node.nodeType === 3 ? node.textContent : '',
  );
  const words = parts.join('');
  // Such as `$15` with a small, raised `50`.
  return element.localName === 'sup' && /^\s*\d{2}\s*$/.test(words) ? `.${words.trim()}` : words;
}

function wordsOf(element: Element): string {
  return wordsIn(element)
    .replace(/\s+/g, ' ')
    .replace(/(\d) ([.,:]\d{2})(?!\d)/g, '$1$2')
    .replace(/(\d[.,:]) (\d{2})(?!\d)/g, '$1$2')
    .trim();
}

/** No further than the card or the row that the name stands in. */
function aroundOf(element: Element): Around[] {
  const all: Around[] = [];
  for (let at: Element | null = element; at !== null && all.length < 5; at = at.parentElement) {
    const isList = at.matches('ul, ol, dl, table, tbody, form, main, header, body');
    const text = isList && at !== element ? '' : wordsOf(at);
    if (text === '' || text.length > 400) {
      break;
    }
    const times = [...at.querySelectorAll('time[datetime]')];
    all.push({ text, times: times.map((one) => one.getAttribute('datetime') ?? '') });
    if (at.matches('li, tr, article, section, [role=listitem], [role=row]')) {
      break;
    }
  }
  return all;
}

/** This page or a part of it, with every open shadow root inside. */
function rootsOf(root: Document | ShadowRoot): (Document | ShadowRoot)[] {
  const inside = [...root.querySelectorAll('*')].map((one) => one.shadowRoot);
  return [root, ...inside.filter((one) => one !== null).flatMap((one) => rootsOf(one))];
}

function spotsOf(names: readonly string[]): Spot[] {
  const all = rootsOf(document).flatMap((root) => [...root.querySelectorAll('*')]);
  return names.flatMap((name) => {
    const word = name.replace(/[$.*+?^{}()|[\]\\]/g, '\\$&').replace(/\s+/g, '\\s+');
    const whole = new RegExp(`(?<![\\p{L}\\p{N}])${word}(?![\\p{L}\\p{N}])`, 'u');
    const has = (one: Element) => whole.test(one.textContent);
    const holders = all.filter(has);
    const deepest = holders.filter((one) => ![...one.children].some(has));
    const seen = deepest.filter((one) => !isPassed(one) && one.closest('nav, footer') === null);
    return seen.slice(0, 50).map((one) => ({
      name,
      where: placeOf(one),
      around: aroundOf(one),
    }));
  });
}

function aboutField(field: HTMLInputElement): string {
  const labels = [...(field.labels ?? [])].map((label) => label.textContent.trim());
  const { name, id, placeholder } = field;
  return [
    `autocomplete=${field.getAttribute('autocomplete') ?? ''}`,
    ...[name, id, placeholder, field.getAttribute('aria-label') ?? '', ...labels],
  ].join(' ');
}

/** What this page and the frames of its own address hold. */
function pagesOf(of: Document): Document[] {
  const inside = [...of.querySelectorAll('iframe')].map((frame) => {
    try {
      return frame.contentDocument;
    } catch {
      return null;
    }
  });
  return [of, ...inside.filter((one) => one !== null).flatMap((one) => pagesOf(one))];
}

function show(names: readonly string[]): Shown {
  const pages = pagesOf(document).flatMap((page) => rootsOf(page));
  const all = (what: string) => pages.flatMap((page) => [...page.querySelectorAll(what)]);
  const fields = all('input').filter((one): one is HTMLInputElement => 'labels' in one);
  const told = all('script[type="application/ld+json"]');
  const policies = document.querySelectorAll('meta[http-equiv="Content-Security-Policy" i]');
  return {
    spots: spotsOf(names),
    told: told.map((one) => one.textContent),
    fields: fields.map((field) => ({ where: placeOf(field), about: aboutField(field) })),
    frames: all('iframe[src]').map((one) => ('src' in one ? String(one.src) : '')),
    policies: [...policies].map((one) => one.getAttribute('content') ?? ''),
  };
}

const REACHED =
  'a[href], button, input, select, textarea, summary, label, iframe, [contenteditable], [tabindex]:not([tabindex^="-"])';
/** Inside of these, the arrow keys go from one to the next. */
const ARROWS =
  '[role=toolbar], [role=menu], [role=menubar], [role=tablist], [role=listbox], [role=radiogroup], [role=tree], [role=grid]';

/** What looks as if it can be pressed, but that no keyboard gets to. */
function doubtful(): Element[] {
  const all = rootsOf(document).flatMap((root) => [...root.querySelectorAll('*')]);
  return all
    .filter((one) => one.matches('[role=button], [role=link], [onclick]') || isHand(one))
    .filter((one) => one.closest(REACHED) === null && one.querySelector(REACHED) === null)
    .filter((one) => one.closest('[aria-disabled=true], [aria-hidden=true]') === null)
    .filter((one) => !(one.hasAttribute('tabindex') && one.closest(ARROWS) !== null))
    .filter((one) => one.checkVisibility() && isNamed(one))
    .slice(0, 200);
}

/** The shade behind a menu can be pressed too, but it says nothing, and Escape does the same. */
function isNamed(element: Element): boolean {
  const isPicture = element.querySelector('img, svg') !== null;
  return isPicture || element.hasAttribute('aria-label') || element.textContent.trim() !== '';
}

/** Only the first of those inside each other, because the others got it from there. */
function isHand(element: Element): boolean {
  const { parentElement } = element;
  const isOne = (one: Element) => getComputedStyle(one).cursor === 'pointer';
  return isOne(element) && (parentElement === null || !isOne(parentElement));
}

/** Whether React or Vue listens for it at the top of the page. */
function isHeard(element: Element): boolean {
  const all: [string, unknown][] = Object.entries(element);
  const said = all
    .filter(([name]) => name.startsWith('__reactProps$') || name === '_vei')
    .map(([, value]) => value);
  return said.some((one) => one instanceof Object && 'onClick' in one);
}

const text = (work: readonly ((...given: never[]) => unknown)[], last: string) =>
  `(() => { const REACHED = ${JSON.stringify(REACHED)}, ARROWS = ${JSON.stringify(ARROWS)};\n${work.map(String).join('\n')}\nreturn ${last}; })()`;

export const SHOW = (names: readonly string[]) =>
  text(
    [placeOf, isPassed, wordsIn, wordsOf, aroundOf, rootsOf, spotsOf, aboutField, pagesOf, show],
    `show(${JSON.stringify(names)})`,
  );
export const DOUBTFUL = text([rootsOf, isHand, isNamed, doubtful], 'doubtful()');
/** Called on one of them. */
export const ABOUT = `function () { ${String(placeOf)}\n${String(isHeard)}
return { where: placeOf(this), isHeard: this.matches('[onclick], [role=button], [role=link]') || isHeard(this) }; }`;
