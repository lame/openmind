// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub, instagram } from '../../testing/harbour-posts.ts';
import { open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const write = async (label: string, text: string) => {
  fireEvent.input(await screen.findByLabelText(label), { target: { value: text } });
};

it('counts along for each network that was picked', async () => {
  const tiktok = { ...instagram, channel_id: 'cha_2', network: 'tiktok', name: 'bay' };
  open('/marketing', {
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
  open('/marketing', hub([]));
  await press('Write a post');
  expect(await screen.findByText('Instagram: 0 of 20 characters')).toBeTruthy();
  fireEvent.input(await screen.findByLabelText('What kind of post'), { target: { value: 'reel' } });
  expect(await screen.findByText(/^Instagram: This network does not take/)).toBeTruthy();
});
