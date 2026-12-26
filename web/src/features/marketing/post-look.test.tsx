// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { draft, hub, instagram, mats } from '../../testing/harbour-posts.ts';
import { open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const tiktok = { ...instagram, channel_id: 'cha_2', network: 'tiktok', name: 'bay' } as const;
const square = { ...mats, media_id: 'med_3', title: 'Shelf', alt_text: '', width: 40, height: 40 };

const look = async () => {
  const title = await screen.findByText('See how it will look');
  const details = title.closest('details');
  if (details === null) {
    throw new Error('it does not open');
  }
  details.open = true;
  fireEvent(details, new Event('toggle'));
};
const write = async (label: string, text: string) => {
  fireEvent.input(await screen.findByLabelText(label), { target: { value: text } });
};
const card = (name: string) => screen.findByRole('figure', { name });

it('shows a post at each place while it is written', async () => {
  open('/marketing', {
    ...hub([]),
    '/api/v1/marketing/channels': { items: [instagram, tiktok] },
  });
  await press('Write a post');
  await look();
  expect(await screen.findByText('First pick where it goes.')).toBeTruthy();
  fireEvent.click(await screen.findByLabelText('Instagram · harbouryoga'));
  fireEvent.click(await screen.findByLabelText('TikTok · bay'));
  await write('Title', 'Hello');
  await write('Text', 'Book a class at https://example.com');
  const folded = await card('Instagram · harbouryoga');
  expect(folded.textContent).toContain('Hello Book a class… more');
  expect(folded.textContent).toContain('Nobody can tap an address');
  expect((await card('TikTok · bay')).textContent).toContain('at https://example.com');
  await write('What kind of post', 'reel');
  expect(await screen.findAllByText(/: This network does not take/)).not.toHaveLength(0);
  expect(screen.queryByRole('figure')).toBeNull();
});

it('shows the pictures in the shape of the first, and says which is cut', async () => {
  const post = { ...draft, body: { ...draft.body, media: ['med_3', 'med_1'] } };
  open('/marketing', { ...hub([], [post]), '/api/v1/marketing/media': { items: [mats, square] } });
  await press('Good morning');
  await look();
  const shown = within(await card('Instagram · harbouryoga'));
  expect((await shown.findByAltText('Shelf')).style.aspectRatio).toBe('100 / 100');
  expect(shown.queryByText(/cut at the edges/)).toBeNull();
  fireEvent.click(shown.getByRole('button', { name: 'Picture 1 of 2: next' }));
  expect((await shown.findByAltText('Twelve mats')).style.aspectRatio).toBe('100 / 100');
  expect(shown.getByText('This one is cut at the edges.')).toBeTruthy();
  fireEvent.click(shown.getByRole('button', { name: 'Picture 2 of 2: next' }));
  expect(await shown.findByAltText('Shelf')).toBeTruthy();
});

it('follows a picture that is picked or taken out', async () => {
  open('/marketing', hub([]));
  await press('Write a post');
  await look();
  await press('Stretching');
  const shown = within(await card('Instagram · harbouryoga'));
  expect(await shown.findByLabelText('Twelve mats')).toBeTruthy();
  await press('Stretching, 1');
  expect(shown.queryByLabelText('Twelve mats')).toBeNull();
});
