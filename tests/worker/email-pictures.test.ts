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

it('shows a picture of an email to whoever opens it, until its people change their mind', async () => {
  const sent = await server.fetch('/api/v1/marketing/media/file?title=Light', {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: owner.origin },
    body: new Uint8Array(longPicture()),
  });
  const media_id = textAt(await sent.json(), 'media_id');
  const address = addressOf(media_id);
  const early = await server.fetch(address);
  expect(early.status, 'nobody said yet whether its people agreed').toBe(404);
  const about = { title: 'Light', alt_text: 'A room', people: 'nobody', version: 1 };
  await owner.post('/api/v1/marketing/media/change', { media_id, ...about });

  const picture = await server.fetch(address);
  expect(picture.status).toBe(200);
  expect(picture.headers.get('Content-Type')).toBe('image/png');
  expect(picture.headers.get('Cache-Control')).toBe('public, max-age=600, s-maxage=3600');
  expect(picture.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
  expect(picture.headers.get('Set-Cookie')).toBeNull();
  expect(Buffer.from(await picture.arrayBuffer()).equals(longPicture())).toBe(true);
});

it('does not show a picture for an address that is not ours, and other sites may see so', async () => {
  const forged = '/api/v1/public/emails/picture/med_00000000010000000000000000.madeup';
  const response = await server.fetch(forged);
  expect(response.status).toBe(404);
  expect(response.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
});
