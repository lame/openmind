import { type Source, showFeed } from './feed.ts';

/**
 * The script a studio puts on its website: `<script type="module" src="…/embed/v1.js">`. Sites keep
 * its address, so it only ever gets more. What would break a site goes into a v2.
 */
const source: Source = {
  origin: new URL(import.meta.url).origin,
  send: window.fetch.bind(window),
};

/** Asks once it is nearly on the screen. */
class FeedElement extends HTMLElement {
  #near: IntersectionObserver | undefined;

  connectedCallback(): void {
    this.#near = new IntersectionObserver(
      (seen, near) => {
        if (seen.some(({ isIntersecting }) => isIntersecting)) {
          near.disconnect();
          void showFeed(this, source);
        }
      },
      { rootMargin: '600px' },
    );
    this.#near.observe(this);
  }

  disconnectedCallback(): void {
    this.#near?.disconnect();
  }
}

// A page may have the script twice.
if (customElements.get('openmind-feed') === undefined) {
  customElements.define('openmind-feed', FeedElement);
}
