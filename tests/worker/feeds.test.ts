import { afterAll, beforeAll, expect, it } from 'vitest';
import { longPicture } from './picture.ts';
import { serve } from './server.ts';
import { type Owner, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const marketing = (path: string, input: object) => owner.post(`/api/v1/marketing/${path}`, input);

async function addPicture(): Promise<string> {
  const sent = await server.fetch('/api/v1/marketing/media/file?title=Light', {
    method: 'POST',
    headers: { cookie: owner.cookie(), Origin: owner.origin },
    body: new Uint8Array(longPicture()),
  });
  const media_id = textAt(await sent.json(), 'media_id');
  const about = { title: 'Light', alt_text: 'A room', people: 'nobody', version: 1 };
  await marketing('media/change', { media_id, ...about });
  return media_id;
}

/** A post that went out by hand, and a feed that shows it. */
async function publish(): Promise<{ feed: string; post: string }> {
  const channel = await marketing('channels/create', { network: 'instagram', name: 'Harbour' });
  const channel_id = textAt(channel, 'channel_id');
  const body = { text: 'Good morning', media: [await addPicture()] };
  const made = await marketing('posts/create', { channel_ids: [channel_id], kind: 'image', body });
  const post_id = textAt(made, 'items', 0, 'post_id');
  const posting_times = [{ weekday: 'monday', time: '09:00' }];
  await marketing('channels/set-posting-times', { channel_id, posting_times, version: 1 });
  await marketing('posts/approve', { post_id, when: { type: 'next_free_time' }, version: 1 });
  await marketing('posts/mark-posted', { post_id, version: 2 });
  const feed = { channel_id, name: 'Home page', most: 6, layout: 'grid' };
  return { feed: textAt(await marketing('feeds/create', feed), 'feed_id'), post: post_id };
}

it("shows posts on the studio's own site, and asks us only now and then", async () => {
  const { feed, post } = await publish();
  const show = () => server.fetch(`/api/v1/public/feeds/show?feed_id=${feed}`);
  const shown = await show();
  expect(shown.headers.get('Access-Control-Allow-Origin')).toBe('*');
  expect(shown.headers.get('Cache-Control')).toBe('public, max-age=60, s-maxage=300');
  const answer = await shown.json();
  expect(textAt(answer, 'items', 0, 'text')).toBe('Good morning');
  const address = textAt(answer, 'items', 0, 'picture');
  expect(address.startsWith(owner.origin)).toBe(true);

  const picture = await server.fetch(address);
  expect(picture.headers.get('Content-Type')).toBe('image/png');
  expect(picture.headers.get('Cache-Control')).toBe('public, max-age=600, s-maxage=3600');
  expect(picture.headers.get('Cross-Origin-Resource-Policy')).toBe('cross-origin');
  expect(Buffer.from(await picture.arrayBuffer()).equals(longPicture())).toBe(true);

  await marketing('feeds/hide', { feed_id: feed, post_id: post, hidden: true });
  expect(await (await show()).json()).toEqual(answer);
  const fresh = await server.fetch(`${address}&`);
  expect(fresh.status, 'who has not asked before does not get it').toBe(404);
  expect(fresh.headers.get('Access-Control-Allow-Origin')).toBe('*');
});

it.each([
  ['v1.js', 'openmind-feed'],
  ['flags-v1.js', 'as openFlags'],
  ['flags-server-v1.js', 'as openFlagRules'],
])('gives other sites %s, in one piece', async (name, has) => {
  const script = await server.fetch(`/embed/${name}`);
  expect(script.headers.get('Access-Control-Allow-Origin')).toBe('*');
  expect(script.headers.get('Cache-Control')).toBe('public, max-age=3600');
  const text = await script.text();
  expect(text).toContain(has);
  // Another file would come from the site's own address, or without leave to be read there.
  expect(text).not.toMatch(/\bimport\s*(?:\(|["'{*]|\w+\s+from)/);
  expect(text.length).toBeLessThan(20_000);
});

it('lets a page of another address choose a version and count, and nothing else', async () => {
  const site = { Origin: 'https://www.example.com' };
  const chosen = await server.fetch('/api/v1/public/experiments/choose?slot=home', {
    headers: site,
  });
  expect(await chosen.json()).toEqual({ chosen: null });
  expect(chosen.headers.get('Access-Control-Allow-Origin')).toBe('*');
  expect(chosen.headers.get('Cache-Control')).toBe('no-store');

  const asks = (path: string) => server.fetch(path, { method: 'OPTIONS', headers: site });
  const may = await asks('/api/v1/public/experiments/goal');
  expect([may.status, may.headers.get('Access-Control-Allow-Headers')]).toEqual([
    204,
    'Content-Type, Idempotency-Key',
  ]);
  const mayNot = await asks('/api/v1/people');
  expect(mayNot.headers.get('Access-Control-Allow-Origin')).toBeNull();
  const counted = await server.fetch('/api/v1/public/experiments/goal', {
    method: 'POST',
    headers: { ...site, 'Idempotency-Key': 'one-press-of-many' },
    body: JSON.stringify({ goal: 'clicked', visitor: 'a-visitor-of-this-test' }),
  });
  expect(counted.status).toBe(200);
  expect(counted.headers.get('Access-Control-Allow-Origin')).toBe('*');
});
