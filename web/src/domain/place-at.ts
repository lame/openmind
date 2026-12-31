/** The full address of this page, from the origin and the path, query and fragment that the router keeps. */
export const hereAt = (origin: string, href: string): string => new URL(href, origin).href;

const isLoopback = (hostname: string): boolean =>
  hostname === 'localhost' || hostname === '127.0.0.1';

/** A plain `https:` origin, or `http:` for a local instance, with nothing else on it. */
function isPlainOrigin(at: URL): boolean {
  const isAllowed =
    at.protocol === 'https:' || (at.protocol === 'http:' && isLoopback(at.hostname));
  return (
    isAllowed &&
    at.username === '' &&
    at.password === '' &&
    at.pathname === '/' &&
    at.search === '' &&
    at.hash === ''
  );
}

/**
 * The same path, query and fragment at the new address of a studio. Nothing when the address is no
 * plain origin that we may follow, or when it is the one we are already at.
 */
export function placeAt(address: string, here: string): string | null {
  if (/[?#\s]/.test(address)) {
    return null;
  }
  let at: URL;
  let own: URL;
  try {
    at = new URL(address);
    own = new URL(here);
  } catch {
    return null;
  }
  if (!isPlainOrigin(at) || at.origin === own.origin) {
    return null;
  }
  return `${at.origin}${own.pathname}${own.search}${own.hash}`;
}
