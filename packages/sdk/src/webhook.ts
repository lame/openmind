import type { Schemas } from './calls.ts';

/** What Openmind tells a server of the studio's own. More kinds may come: pass over the others. */
export type News = Schemas['PublicEvent'];

export interface Received {
  /** The text as it came. Read it before anything turns it into an object. */
  readonly body: string;
  /** The header `Openmind-Signature`. */
  readonly signature: string | null | undefined;
  /** What the settings showed once. It stays among the secrets of the server. */
  readonly secret: string;
  /** Milliseconds since 1970. */
  readonly now: number;
}

const OLDEST = 5 * 60;
const HMAC = { name: 'HMAC', hash: 'SHA-256' };

const bytesOf = (hex: string): Uint8Array<ArrayBuffer> =>
  Uint8Array.from(hex.match(/../g) ?? [], (pair) => Number.parseInt(pair, 16));

/** What is behind each `name=` of the header. There are two marks while a secret is replaced. */
const partsOf = (signature: string, name: string): string[] =>
  signature
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part.startsWith(`${name}=`))
    .map((part) => part.slice(name.length + 1));

/** What came, if it is from Openmind and not old. Anyone can send something to an open address. */
export async function readWebhook(received: Received): Promise<News | null> {
  const { body, signature, secret, now } = received;
  const [at] = partsOf(signature ?? '', 't');
  if (at === undefined || !(Math.abs(now / 1000 - Number(at)) <= OLDEST)) {
    return null;
  }
  const text = new TextEncoder();
  const key = await crypto.subtle.importKey('raw', text.encode(secret), HMAC, false, ['verify']);
  const said = text.encode(`${at}.${body}`);
  for (const mark of partsOf(signature ?? '', 'v1')) {
    if (await crypto.subtle.verify('HMAC', key, bytesOf(mark), said)) {
      const news: unknown = JSON.parse(body);
      // eslint-disable-next-line @typescript-eslint/consistent-type-assertions -- the mark shows that Openmind wrote it
      return news as News;
    }
  }
  return null;
}
