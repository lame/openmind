import { createHmac, hkdfSync } from 'node:crypto';
import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { ROOT_SECRET, serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

/** The address that an email carries for a picture, made as `core::mail_page` makes it. */
function addressOf(media_id: string): string {
  const root = Buffer.from(ROOT_SECRET, 'base64url');
  const key = Buffer.from(hkdfSync('sha256', root, 'openmind', 'email picture', 64));
  const mark = createHmac('sha256', key).update(media_id).digest('base64url');
  return `/api/v1/public/emails/picture/${media_id}.${mark}`;
}

async function addPicture(): Promise<string> {
  const sent = await server.fetch('/api/v1/marketing/media/file?title=Light', {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: owner.origin },
    body: new Uint8Array(longPicture()),
  });
  const media_id = textAt(await sent.json(), 'media_id');
  const about = { title: 'Light', alt_text: 'A room', people: 'nobody', version: 1 };
  await owner.post('/api/v1/marketing/media/change', { media_id, ...about });
  return media_id;
}

it('shows a picture of an email to whoever opens it, without a sign-in', async () => {
  const picture = await server.fetch(addressOf(await addPicture()));
  expect(picture.status).toBe(200);
  expect(picture.headers.get('Content-Type')).toBe('image/png');
  expect(picture.headers.get('Cache-Control')).toBe('public, max-age=600, s-maxage=3600');
  expect(picture.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
  expect(picture.headers.get('Set-Cookie')).toBeNull();
  expect(Buffer.from(await picture.arrayBuffer()).equals(longPicture())).toBe(true);
});

/** Asks for so many pictures that are not there, from one network. */
async function statusesOf(address: (media_id: string) => string, network: string) {
  // More than twice the limit, because a new minute can begin in the middle.
  const asked = Array.from({ length: 250 }, async (_, at) => {
    const media_id = `med_${String(at + 100).padStart(26, '0')}`;
    const headers = { 'CF-Connecting-IP': network };
    return (await server.fetch(address(media_id), { headers })).status;
  });
  return new Set(await Promise.all(asked));
}

it('counts no picture whose address is ours against a network, and every other', async () => {
  expect(await statusesOf(addressOf, '192.0.2.31')).toEqual(new Set([404]));
  const forged = (media_id: string) => `/api/v1/public/emails/picture/${media_id}.madeup`;
  expect(await statusesOf(forged, '192.0.2.32')).toEqual(new Set([404, 429]));
  const asks = (media_id: string) => `${addressOf(media_id)}?again=1`;
  expect(await statusesOf(asks, '192.0.2.33')).toEqual(new Set([404, 429]));
});

it('says for how long a picture that is not shown stays so', async () => {
  const gone = await server.fetch(addressOf('med_00000000090000000000000000'));
  expect(gone.status).toBe(404);
  expect(gone.headers.get('Cache-Control')).toBe('public, max-age=60, s-maxage=300');
  expect(gone.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
});

it('does not show a picture for an address that is not ours, and other sites may see so', async () => {
  const forged = '/api/v1/public/emails/picture/med_00000000010000000000000000.madeup';
  const response = await server.fetch(forged);
  expect(response.status).toBe(404);
  expect(response.headers.get('Cache-Control')).not.toContain('public');
  expect(response.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
});
