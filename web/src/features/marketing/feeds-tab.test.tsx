// @vitest-environment happy-dom
import { cleanup, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { hub, instagram, mats } from '../../testing/harbour-posts.ts';
import { open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const list = '/api/v1/marketing/feeds';
const at = (step: string) => `${list}/${step}`;

const home: Schemas['FeedInfo'] = {
  feed_id: 'fed_1',
  channel_id: instagram.channel_id,
  name: 'Home page',
  hashtag: 'yoga',
  most: 1,
  layout: 'row',
  version: 4,
};
const choice = (id: string, text: string, hidden = false): Schemas['FeedChoice'] => ({
  post: {
    post_id: id,
    text,
    link: null,
    posted_at: '2027-01-05T14:00:00Z',
    picture: 'https://studio.example/picture',
    alt_text: 'Twelve mats',
    media: 1,
  },
  medium: mats,
  hidden,
});
const show = (feeds: readonly Schemas['FeedInfo'][], answers = {}) =>
  open('/marketing/feeds', { ...hub([]), [list]: { items: feeds }, ...answers });
const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

it('makes a feed of a channel', async () => {
  const sent = show([], { [at('create')]: { feed_id: 'fed_1' } });
  expect(await screen.findByText('There is no feed yet.')).toBeTruthy();
  await press('Make a feed');
  await type('Name', 'Home page');
  await type('How many posts at most', '6');
  await type('Only with this hashtag', '#yoga');
  await press('Save');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { channel_id: 'cha_1', name: 'Home page', most: 6, hashtag: '#yoga', layout: 'grid' },
    ]);
  });
});

it('changes one from the state it was opened in, and removes it', async () => {
  const sent = show([home], { [at('change')]: {}, [at('remove')]: {} });
  expect(
    await screen.findByText(
      'Instagram · harbouryoga · The newest post · #yoga · One row to swipe through',
    ),
  ).toBeTruthy();
  await press('Change: Home page');
  await type('Only with this hashtag', '');
  await press('Save');
  await isClosed();
  await press('Remove the feed: Home page');
  await press('Remove the feed');
  await isClosed();
  expect(sent.map(({ input }) => input)).toEqual([
    { feed_id: 'fed_1', name: 'Home page', most: 1, hashtag: null, layout: 'row', version: 4 },
    { feed_id: 'fed_1' },
  ]);
});

async function unfold(title: string): Promise<void> {
  const summary = await screen.findByText(title);
  const details = summary.closest('details');
  if (details === null) {
    throw new Error('it does not open');
  }
  details.open = true;
  details.dispatchEvent(new Event('toggle'));
}

it('says which posts are on the website, and hides one', async () => {
  const items = [choice('p1', 'First', true), choice('p2', 'Second\nmore'), choice('p3', '')];
  const sent = show([home], { [at('posts')]: { items }, [at('hide')]: {} });
  await unfold('Choose the posts');
  const row = (await screen.findByText('Second')).closest('li');
  if (row === null) {
    throw new Error('no row');
  }
  expect(within(row).getByText('On the website')).toBeTruthy();
  expect(screen.getByText('There is no room for it')).toBeTruthy();
  await press('Hide: Second');
  await press('Show again: First');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { feed_id: 'fed_1', post_id: 'p2', hidden: true },
      { feed_id: 'fed_1', post_id: 'p1', hidden: false },
    ]);
  });
});

it('says when a post could not be hidden', async () => {
  const items = [choice('p1', 'First')];
  show([home], { [at('posts')]: { items }, [at('hide')]: refused('not_allowed') });
  await unfold('Choose the posts');
  await press('Hide: First');
  expect(await screen.findByRole('alert')).toBeTruthy();
});

it('gives the code for the website', async () => {
  const copied: string[] = [];
  const copy = (text: string) => {
    copied.push(text);
    return Promise.resolve(true);
  };
  open('/marketing/feeds', { ...hub([]), [list]: { items: [home] } }, { copy });
  await unfold('Put it on your website');
  await press('Copy the code: Home page');
  expect(copied).toEqual([
    '<script type="module" src="https://studio.example/embed/v1.js"></script>\n' +
      '<openmind-feed feed="fed_1">See our posts</openmind-feed>',
  ]);
});
