// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub, instagram } from '../../testing/harbour-posts.ts';
import { typed } from '../../domain/typed.ts';
import { open, press } from '../../testing/screen.tsx';
import { countsFor } from './counts.tsx';

afterEach(cleanup);

const write = async (label: string, text: string) => {
  fireEvent.input(await screen.findByLabelText(label), { target: { value: text } });
};

it('counts along for each network that was picked', async () => {
  const tiktok = { ...instagram, channel_id: 'cha_2', network: 'tiktok', name: 'bay' };
  open('/marketing/posts', {
    ...hub([]),
    '/api/v1/marketing/channels': { items: [instagram, tiktok] },
  });
  await press('Write a post');
  await write('Text', 'Hi 👋 #yoga #bay and more');
  expect(screen.queryByText(/of 50 characters/)).toBeNull();
  fireEvent.click(await screen.findByLabelText('Instagram · harbouryoga'));
  fireEvent.click(await screen.findByLabelText('TikTok · bay'));
  expect(await screen.findByText('Instagram: 27 of 20 characters')).toBeTruthy();
  expect(screen.getByText('TikTok: 27 of 50 characters')).toBeTruthy();
  expect(screen.getByText('Instagram: 2 of 1 hashtags')).toBeTruthy();
  await write('Title', 'Hello');
  expect(await screen.findByText('TikTok: 5 of 10 characters in the title')).toBeTruthy();
});

it('says at once when a network does not take such a post', async () => {
  open('/marketing/posts', hub([]));
  await press('Write a post');
  expect(await screen.findByText('Instagram: 0 of 20 characters')).toBeTruthy();
  fireEvent.input(await screen.findByLabelText('What kind of post'), { target: { value: 'reel' } });
  expect(await screen.findByText(/^Instagram: This network does not take/)).toBeTruthy();
});

it('says it aloud only when something does not fit', async () => {
  open('/marketing/posts', hub([]));
  await press('Write a post');
  await write('Text', 'Short');
  await screen.findByText('Instagram: 5 of 20 characters');
  expect(screen.queryByText(/does not fit yet/)).toBeNull();
  await write('Text', 'Longer than that network takes');
  const said = await screen.findByText('This does not fit yet: Instagram');
  expect(said.closest('[role=status]')).toBeTruthy();
  fireEvent.click(await screen.findByLabelText('Instagram · harbouryoga'));
  expect(screen.queryByText(/of 20 characters/)).toBeNull();
});

it('says when a kind of post shows no text or title', () => {
  const said = new FormData();
  said.set('kind', 'story');
  said.set('body.text', 'Hello');
  said.set('body.title', 'Hi');
  const media = { kinds: 'either', least: 1, most: 1, least_seconds: 0, most_seconds: 0 } as const;
  const look = { letters_shown: null, frame: { type: 'screen', width: 56 } } as const;
  const story = { kind: 'story', title: 'none', text: null, media, look } as const;
  const network = {
    network: 'instagram',
    rules: { kinds: [story], links: 'only_in_profile', first_comment: false, alt_text: false },
  } as const;
  expect(countsFor(network, typed(said))).toEqual(['text_not_possible', 'title_not_possible']);
});
