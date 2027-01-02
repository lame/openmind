// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { draft, hub, instagram, mats, network } from '../../testing/harbour-posts.ts';
import { LOST, open, press } from '../../testing/screen.tsx';

afterEach(cleanup);

const tiktok = { ...instagram, channel_id: 'cha_2', network: 'tiktok', name: 'bay' } as const;
const square = { ...mats, media_id: 'med_3', title: 'Shelf', alt_text: '', width: 40, height: 40 };

/** Beside the made-up kinds: several pictures, a story without words, and Facebook. */
const [image] = network('instagram', 2000).rules.kinds;
const { rules } = network('instagram', 2000);
const carousel = {
  ...image,
  kind: 'carousel',
  media: { ...image?.media, kinds: 'pictures', least: 2, most: 3 },
};
const story = { ...image, kind: 'story', title: 'none', text: null, look: tall() };
function tall() {
  return { letters_shown: null, frame: { type: 'screen', width: 56 } };
}
const facebook = { ...instagram, channel_id: 'cha_3', network: 'facebook', name: 'bay' } as const;
const more = {
  '/api/v1/marketing/channels': { items: [instagram, facebook] },
  '/api/v1/marketing/media': { items: [mats, square] },
  '/api/v1/marketing/networks': {
    items: [
      { network: 'instagram', rules: { ...rules, kinds: [image, carousel, story] } },
      {
        network: 'facebook',
        rules: { ...rules, links: 'clickable', kinds: [{ ...image, title: 'none' }] },
      },
    ],
  },
};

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
  open('/marketing/posts', {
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
  const media = ['med_3', 'med_1'];
  const post = { ...draft, kind: 'carousel', body: { ...draft.body, media } } as const;
  open('/marketing/posts', { ...hub([], [post]), ...more });
  await press('Good morning');
  await look();
  const shown = within(await card('Instagram · harbouryoga'));
  expect((await shown.findByAltText('Shelf')).style.aspectRatio).toBe('100 / 100');
  expect(shown.queryByText(/Cut at the edges/)).toBeNull();
  fireEvent.click(shown.getByRole('button', { name: '1 of 2: next' }));
  expect((await shown.findByAltText('Twelve mats')).style.aspectRatio).toBe('100 / 100');
  expect(shown.getByText('Cut at the edges here.')).toBeTruthy();
  fireEvent.click(shown.getByRole('button', { name: '2 of 2: next' }));
  expect(await shown.findByAltText('Shelf')).toBeTruthy();
});

it('follows a picture that is picked or taken out', async () => {
  open('/marketing/posts', hub([]));
  await press('Write a post');
  await look();
  const shown = within(await card('Instagram · harbouryoga'));
  expect(shown.getByText('It has 0 pictures or videos. It needs at least 1.')).toBeTruthy();
  await press('Mats');
  expect(await shown.findByAltText('Twelve mats')).toBeTruthy();
  await press('Mats, 1');
  expect(shown.queryByAltText('Twelve mats')).toBeNull();
  await press('Stretching');
  expect(await shown.findByText(/^Number 1 is a video/)).toBeTruthy();
  expect(shown.queryByLabelText('Twelve mats')).toBeNull();
});

it('goes back to the first picture when the one it showed is taken out', async () => {
  open('/marketing/posts', { ...hub([]), ...more });
  await press('Write a post');
  await write('What kind of post', 'carousel');
  fireEvent.click(await screen.findByLabelText('Instagram · harbouryoga'));
  await press('Mats');
  await press('Shelf');
  await look();
  const shown = within(await card('Instagram · harbouryoga'));
  fireEvent.click(await shown.findByRole('button', { name: '1 of 2: next' }));
  expect(await shown.findByAltText('Shelf')).toBeTruthy();
  await press('Shelf, 2');
  expect(await shown.findByAltText('Twelve mats')).toBeTruthy();
});

it('shows words only where the network does', async () => {
  open('/marketing/posts', { ...hub([]), ...more });
  await press('Write a post');
  fireEvent.click(await screen.findByLabelText('Instagram · harbouryoga'));
  fireEvent.click(await screen.findByLabelText('Facebook · bay'));
  await press('Mats');
  await write('Title', 'Hello');
  await write('Text', 'www.example.com');
  await look();
  const words = async (name: string) => (await card(name)).textContent;
  expect(await words('Facebook · bay')).toBe(
    'Facebook · baywww.example.… moreCut at the edges here.',
  );
  expect(await words('Instagram · harbouryoga')).toContain('Hello www');
  expect(await words('Instagram · harbouryoga')).toContain('Nobody can tap');
  expect((await card('Facebook · bay')).querySelector('[class*=screen]')).toBeNull();
  await write('What kind of post', 'story');
  expect(await words('Instagram · harbouryoga')).toBe('Instagram · harbouryoga');
  expect((await card('Instagram · harbouryoga')).querySelector('[class*=screen]')).toBeTruthy();
});

it('says when the networks cannot be read', async () => {
  open('/marketing/posts', { ...hub([]), '/api/v1/marketing/networks': LOST });
  await press('Write a post');
  await look();
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy();
});
