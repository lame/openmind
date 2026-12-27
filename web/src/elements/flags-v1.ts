import { type Around, type Asking, type Flags, openFlags } from './flags.ts';

/**
 * What a website imports to use flags: `import { openFlags } from '…/embed/flags-v1.js'`. Sites keep
 * its address, so it only ever gets more. What would break a site goes into a v2.
 */

const KEPT = 'openmind-flags';
const VISITOR = 'openmind-visitor';

/** A browser may refuse to keep anything, and a build has nowhere to. */
function take(name: string): string | null {
  try {
    return window.localStorage.getItem(name);
  } catch {
    return null;
  }
}

function put(name: string, text: string): void {
  try {
    window.localStorage.setItem(name, text);
  } catch {
    // Then the next page asks again.
  }
}

/** As `crypto.randomUUID` makes it, which older browsers and pages without https do not have. */
function makeId(): string {
  const bytes = crypto.getRandomValues(new Uint8Array(16));
  const hex = Array.from(bytes, (byte, place) => {
    const marked = { 6: (byte % 16) + 64, 8: (byte % 64) + 128 }[place] ?? byte;
    return marked.toString(16).padStart(2, '0');
  }).join('');
  return hex.replace(/^(.{8})(.{4})(.{4})(.{4})/, '$1-$2-$3-$4-');
}

const hasPage = typeof document !== 'undefined';

const around: Around = {
  origin: new URL(import.meta.url).origin,
  send: globalThis.fetch.bind(globalThis),
  kept: {
    take: () => take(KEPT),
    put: (text) => {
      put(KEPT, text);
    },
  },
  now: () => performance.timeOrigin + performance.now(),
  makeId,
  after: (milliseconds, call, repeats = false) => {
    const timer = repeats ? setInterval(call, milliseconds) : setTimeout(call, milliseconds);
    return () => {
      clearInterval(timer);
    };
  },
  onLeave: (call) => {
    if (!hasPage) {
      return () => undefined;
    }
    const isAway = () => {
      if (document.visibilityState === 'hidden') {
        call();
      }
    };
    document.addEventListener('visibilitychange', isAway);
    return () => {
      document.removeEventListener('visibilitychange', isAway);
    };
  },
};

const opened = new Set<Flags>();

function open(asking: Asking): Flags {
  const flags = openFlags(asking, around);
  opened.add(flags);
  return flags;
}

/**
 * The random id of this browser, made now if it has none. Only for visitors who agreed to one.
 * `undefined` where the browser keeps nothing: with another id on each page, one visitor would count
 * as many, and get something else each time.
 */
function rememberVisitor(): string | undefined {
  const kept = take(VISITOR);
  if (kept !== null && kept !== '') {
    return kept;
  }
  const made = makeId();
  put(VISITOR, made);
  return take(VISITOR) === made ? made : undefined;
}

/** What is open would send the id again, and keep it with the next answer. */
function dropVisitor(): void {
  for (const flags of opened) {
    void flags.change({ visitor: undefined });
  }
}

if (hasPage) {
  // Another page of the site forgot them. The key is null when everything was taken away.
  window.addEventListener('storage', ({ key, newValue }) => {
    if ((key === VISITOR || key === null) && newValue === null) {
      dropVisitor();
    }
  });
}

/** The visitor does not agree any more. What is open goes on without their id. */
function forgetVisitor(): void {
  dropVisitor();
  try {
    window.localStorage.removeItem(VISITOR);
    window.localStorage.removeItem(KEPT);
  } catch {
    // Then nothing was kept.
  }
}

export { forgetVisitor, open as openFlags, rememberVisitor };
