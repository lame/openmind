// @vitest-environment happy-dom
import { beforeEach, expect, it } from 'vitest';
import type { Schemas } from '../api/client.ts';
import { nameOf, showFeed } from './feed.ts';

const post: Schemas['FeedPost'] = {
  post_id: 'pst_1',
  text: 'Good morning',
  link: 'https://www.instagram.com/p/1',
  posted_at: '2027-01-05T14:00:00Z',
  picture: 'https://book.example.com/picture/1',
  alt_text: 'Twelve mats',
  media: 1,
};
const feed: Schemas['FeedShown'] = {
  network: 'instagram',
  channel: 'harbouryoga',
  link: 'https://www.instagram.com/harbouryoga',
  layout: 'row',
  items: [post, { ...post, post_id: 'pst_2', link: null, alt_text: '' }],
};

let host: HTMLElement;
beforeEach(() => {
  host = document.createElement('div');
  host.setAttribute('feed', 'fed_1');
  host.textContent = 'See us on Instagram';
});

async function show(answer: () => Response): Promise<string[]> {
  const asked: string[] = [];
  await showFeed(host, {
    origin: 'https://book.example.com',
    send: (address) => {
      asked.push(typeof address === 'string' ? address : '');
      return new Promise((resolve) => {
        resolve(answer());
      });
    },
  });
  return asked;
}

it('shows each post with its picture, and leads to it', async () => {
  const asked = await show(() => Response.json(feed));
  expect(asked).toEqual(['https://book.example.com/api/v1/public/feeds/show?feed_id=fed_1']);
  const root = host.shadowRoot;
  const pictures = Array.from(root?.querySelectorAll('img') ?? []);
  expect(pictures.map(({ alt, src }) => [alt, src])).toEqual([
    ['Twelve mats', post.picture],
    ['Good morning', post.picture],
  ]);
  const links = Array.from(root?.querySelectorAll('a') ?? []);
  expect(links.map(({ href, rel }) => [href, rel])).toEqual([
    [post.link, 'noopener noreferrer'],
    [feed.link, 'noopener noreferrer'],
  ]);
  expect(root?.querySelector('ul')?.className).toBe('row');
  expect(root?.querySelector('p')?.textContent).toBe('harbouryoga · Instagram');
});

it.each([
  ['has no posts', () => Response.json({ ...feed, items: [] })],
  ['is gone', () => Response.json({ code: 'not_found' }, { status: 404 })],
  ['answers something else', () => Response.json('hello')],
  [
    'is not reached',
    () => {
      throw new TypeError('lost');
    },
  ],
])('leaves what the page had when the feed %s', async (_, answer) => {
  await show(answer);
  expect([host.shadowRoot, host.textContent]).toEqual([null, 'See us on Instagram']);
});

it('leaves out a post whose picture is gone, and with the last one the whole feed', async () => {
  await show(() => Response.json(feed));
  const pictures = Array.from(host.shadowRoot?.querySelectorAll('img') ?? []);
  pictures[0]?.dispatchEvent(new Event('error'));
  expect(host.shadowRoot?.querySelectorAll('li')).toHaveLength(1);
  pictures[1]?.dispatchEvent(new Event('error'));
  expect(host.shadowRoot?.innerHTML).toBe('<slot></slot>');
});

it('leads nowhere that is no web page', async () => {
  const items = [{ ...post, link: 'javascript:alert(1)' }];
  await show(() => Response.json({ ...feed, link: 'data:text/html,x', items }));
  expect(host.shadowRoot?.querySelectorAll('a')).toHaveLength(0);
});

it('takes what is there for the name of a post, and no more than is easy to listen to', () => {
  expect(nameOf({ ...post, alt_text: ' ', text: 'One\n\n two' }, 'h')).toBe('One two');
  expect(nameOf({ ...post, alt_text: '', text: '' }, 'harbouryoga')).toBe('harbouryoga');
  expect(nameOf({ ...post, alt_text: '😀'.repeat(121) }, 'h')).toBe(`${'😀'.repeat(120)}…`);
});
