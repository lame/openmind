import type { Schemas } from '../api/client.ts';

type Feed = Schemas['FeedShown'];
type Post = Schemas['FeedPost'];

/** Where the element asks, and how. */
export interface Source {
  /** The instance that this script came from. */
  readonly origin: string;
  readonly send: typeof fetch;
}

/** The site can set these, and style the parts `list`, `post`, `picture` and `channel`. */
const LOOK = `
:host { display: block; }
ul { display: grid; gap: var(--openmind-gap, 0.5rem); margin: 0; padding: 0; list-style: none;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, var(--openmind-post-width, 10rem)), 1fr)); }
ul.row { grid-auto-flow: column; grid-template-columns: none; overflow-x: auto;
  grid-auto-columns: min(80%, var(--openmind-post-width, 16rem)); scroll-snap-type: x proximity; }
li { scroll-snap-align: start; }
a { color: inherit; }
li > * { display: block; aspect-ratio: 1; overflow: hidden;
  border-radius: var(--openmind-radius, 0.5rem); background: rgb(128 128 128 / 20%); }
img { display: block; width: 100%; height: 100%; object-fit: cover; }
p { margin: var(--openmind-gap, 0.5rem) 0 0; }
:focus-visible { outline: 3px solid currentColor; outline-offset: 2px; }
/* The row cuts off what lies outside of it. */
ul.row :focus-visible { outline-offset: -3px; }
`;

const NETWORKS: Readonly<Record<Feed['network'], string>> = {
  instagram: 'Instagram',
  facebook: 'Facebook',
  google_business: 'Google',
  tiktok: 'TikTok',
  youtube: 'YouTube',
  threads: 'Threads',
  pinterest: 'Pinterest',
  linkedin: 'LinkedIn',
};

const LONGEST_NAME = 120;

/** What a screen reader says for a post: what its picture shows, or else how its text begins. */
export function nameOf({ alt_text, text }: Post, channel: string): string {
  const said = alt_text.trim() || text.trim().replaceAll(/\s+/g, ' ');
  const letters = Array.from(said || channel);
  return letters.length > LONGEST_NAME
    ? `${letters.slice(0, LONGEST_NAME).join('').trimEnd()}…`
    : letters.join('');
}

function make<Name extends keyof HTMLElementTagNameMap>(
  name: Name,
  part: string,
  ...inside: readonly (Node | string)[]
): HTMLElementTagNameMap[Name] {
  const element = document.createElement(name);
  element.setAttribute('part', part);
  element.append(...inside);
  return element;
}

/** Leads out of the site, so the site stays open. */
function leading(link: string, part: string, inside: Node | string): HTMLAnchorElement {
  const anchor = make('a', part, inside);
  anchor.href = link;
  anchor.target = '_blank';
  anchor.rel = 'noopener noreferrer';
  return anchor;
}

const isWeb = (link: string | null | undefined): link is string =>
  link?.startsWith('https://') ?? false;

function drawPost(post: Post, channel: string): HTMLLIElement {
  const picture = make('img', 'picture');
  picture.loading = 'lazy';
  picture.decoding = 'async';
  picture.alt = nameOf(post, channel);
  picture.src = post.picture;
  const tile = isWeb(post.link)
    ? leading(post.link, 'post', picture)
    : make('div', 'post', picture);
  const item = document.createElement('li');
  item.append(tile);
  return item;
}

/** A post may have been hidden since we heard of it, and then its picture is gone. */
function leaveOutLost(root: ShadowRoot, list: HTMLUListElement): void {
  for (const picture of list.querySelectorAll('img')) {
    picture.addEventListener('error', () => {
      picture.closest('li')?.remove();
      if (list.childElementCount === 0) {
        // What stands between the tags of the site shows here.
        root.replaceChildren(document.createElement('slot'));
      }
    });
  }
}

function draw(host: HTMLElement, feed: Feed): void {
  const name = `${feed.channel} · ${NETWORKS[feed.network]}`;
  const list = make('ul', 'list', ...feed.items.map((post) => drawPost(post, feed.channel)));
  list.className = feed.layout;
  list.setAttribute('aria-label', name);
  const about = make('p', 'channel', isWeb(feed.link) ? leading(feed.link, 'link', name) : name);
  // A sheet made here is allowed on sites that forbid styles in the page.
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(LOOK);
  const root = host.shadowRoot ?? host.attachShadow({ mode: 'open' });
  root.adoptedStyleSheets = [sheet];
  root.replaceChildren(list, about);
  leaveOutLost(root, list);
}

const isFeed = (answer: unknown): answer is Feed =>
  typeof answer === 'object' &&
  answer !== null &&
  'items' in answer &&
  Array.isArray(answer.items) &&
  'network' in answer;

async function read(id: string, { origin, send }: Source): Promise<Feed | null> {
  try {
    const response = await send(
      `${origin}/api/v1/public/feeds/show?feed_id=${encodeURIComponent(id)}`,
      { credentials: 'omit' },
    );
    const answer: unknown = response.ok ? await response.json() : null;
    return isFeed(answer) ? answer : null;
  } catch {
    return null;
  }
}

/**
 * Shows the feed in place of what stands between the tags. That stays if there is nothing to show or
 * we can't be reached, so a site is never worse off.
 */
export async function showFeed(host: HTMLElement, source: Source): Promise<void> {
  const id = host.getAttribute('feed');
  const feed = id === null ? null : await read(id, source);
  if (feed !== null && feed.items.length > 0) {
    draw(host, feed);
  }
}
