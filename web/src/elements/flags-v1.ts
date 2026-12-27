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
  makeId: () => crypto.randomUUID(),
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

const open = (asking: Asking): Flags => openFlags(asking, around);

/** The random id of this browser, made now if it has none. Only for visitors who agreed to one. */
function rememberVisitor(): string {
  const kept = take(VISITOR);
  if (kept !== null && kept !== '') {
    return kept;
  }
  const made = crypto.randomUUID();
  put(VISITOR, made);
  return made;
}

/** The visitor does not agree any more. */
function forgetVisitor(): void {
  try {
    window.localStorage.removeItem(VISITOR);
    window.localStorage.removeItem(KEPT);
  } catch {
    // Then nothing was kept.
  }
}

export { forgetVisitor, open as openFlags, rememberVisitor };
