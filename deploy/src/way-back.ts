import { isFields, type Json } from './json.ts';

/** Cloudflare keeps every change of a database for so long. */
const KEPT_MS = 30 * 24 * 60 * 60 * 1000;

/** Where a database was right before a release changed it. */
export interface WayBack {
  readonly bookmark: string;
  readonly at_ms: number;
}

export function wayBackOf(value: Json | undefined): WayBack | null {
  if (!isFields(value)) {
    return null;
  }
  const { bookmark, at_ms } = value;
  return typeof bookmark === 'string' && typeof at_ms === 'number' ? { bookmark, at_ms } : null;
}

/** What to write down, as long as it is of use. */
export function wayBackWords(wayBack: WayBack | null, now: number): string | null {
  if (wayBack === null || now - wayBack.at_ms > KEPT_MS) {
    return null;
  }
  const [until = ''] = new Date(wayBack.at_ms + KEPT_MS).toISOString().split('T');
  return `Right before its last change of the database, Openmind noted where the data was. Cloudflare can show it as it was then until ${until}: bookmark ${wayBack.bookmark}`;
}
