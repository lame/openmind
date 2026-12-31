// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager, office } from '../../testing/harbour-week.ts';
import { ana, harbour, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const flow: Schemas['VideoInfo'] = {
  video_id: 'vid_1',
  copy: { en: { title: 'Flow', description: 'For the evening.' } },
  state: 'ready',
  percent: 100,
  seconds: 1210,
  access: { access: 'chosen', product_ids: ['prd_1'], person_ids: ['per_5'] },
  people: [{ person_id: 'per_5', name: 'Eve Hill' }],
  created_at: '2027-01-04T14:00:00Z',
  version: 4,
};
const coming: Schemas['VideoInfo'] = {
  ...flow,
  video_id: 'vid_2',
  copy: { en: { title: 'Rest', description: '' } },
  state: 'processing',
  percent: 40,
  seconds: null,
  access: { access: 'everyone', product_ids: [], person_ids: [] },
  people: [],
};
const ten = {
  product_id: 'prd_1',
  copy: { en: { name: 'Ten classes', summary: '' } },
  terms: { type: 'pack' },
};
const player = 'https://customer-abc.cloudflarestream.com/token/iframe';
const kept: Schemas['OfficeVideos'] = {
  is_set_up: true,
  items: [flow, coming],
  usual: { access: 'chosen', product_ids: [], person_ids: [] },
};
const desk = {
  ...office,
  '/api/v1/me': manager,
  '/api/instance': { ...harbour, languages: ['en'], features: ['videos', 'webinars'] },
  '/api/v1/products/office': { items: [ten], sellers: [] },
  '/api/v1/videos/office': kept,
  '/api/v1/videos/watch': { url: player, until: '2027-01-05T19:00:00Z' },
};

const isGone = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });

it('shows a client what they can watch, and what opens the rest', async () => {
  const shown: Schemas['VideoShown'] = {
    video_id: 'vid_1',
    copy: flow.copy,
    seconds: 1210,
    access: 'everyone',
    may_watch: true,
    comes_with: [],
  };
  const closed: Schemas['VideoShown'] = {
    ...shown,
    video_id: 'vid_2',
    copy: { en: { title: 'Rest', description: '' } },
    access: 'chosen',
    may_watch: false,
    comes_with: [{ product_id: 'prd_1', name: { en: 'Ten classes' } }],
  };
  open('/videos', {
    ...desk,
    '/api/v1/me': ana,
    '/api/v1/videos': { items: [shown, closed] },
  });
  expect(await screen.findByText('Comes with Ten classes.')).toBeTruthy();
  expect(screen.getAllByText('20 minutes')).toBeTruthy();
  expect(screen.queryByText('Manage the videos')).toBeNull();
  // Nothing comes from outside before they ask for it.
  expect(document.querySelector('iframe')).toBeNull();
  await press('Watch: Flow');
  expect((await screen.findByTitle('Flow')).getAttribute('src')).toBe(player);
  await press('Close');
  await isGone();
});

it('lets a visitor sign in to see more', async () => {
  open('/videos', {
    ...desk,
    '/api/v1/me': refused('needs_sign_in'),
    '/api/v1/videos': { items: [] },
  });
  expect(await screen.findByText('Sign in to see the videos that are open to you.')).toBeTruthy();
});

it('changes who may watch a video', async () => {
  const eve = { person_id: 'per_6', given_name: 'Flo', family_name: 'Reed' };
  const sent = open('/videos/manage', {
    ...desk,
    '/api/v1/people': { items: [eve] },
    '/api/v1/videos/change': {},
  });
  expect(await screen.findByText('20 minutes · Ten classes, 1 client')).toBeTruthy();
  expect(await screen.findByText('40% · Everyone, also without signing in')).toBeTruthy();
  await press('Change: Flow');
  await type('Find a client by name, email or phone', 'flo');
  await press('Search');
  await press('Choose');
  await press('Remove: Eve Hill');
  await type('Title', 'Slow flow');
  await press('Save');
  await isGone();
  expect(sent).toMatchObject([
    {
      path: '/api/v1/videos/change',
      input: {
        video_id: 'vid_1',
        copy: { en: { title: 'Slow flow', description: 'For the evening.' } },
        access: { access: 'chosen', product_ids: ['prd_1'], person_ids: ['per_6'] },
        version: 4,
      },
    },
  ]);
});

it('sends a video, and says what is missing first', async () => {
  const at = (offset: string) => new Response(null, { headers: { 'Upload-Offset': offset } });
  const held: boolean[] = [];
  const sent = open(
    '/videos/manage',
    {
      ...desk,
      '/api/v1/videos/start': {
        video_id: 'vid_3',
        upload_url: 'https://upload.example/tus/1',
        until: '2027-01-05T19:00:00Z',
      },
      'https://upload.example/tus/1': [at('0'), at('5')],
      '/api/v1/videos/check': {},
    },
    {
      lengthOf: () => Promise.resolve(59.3),
      holdPage: () => {
        held.push(true);
        return () => void held.push(false);
      },
    },
  );
  await press('Add a video');
  await press('Send');
  expect(await screen.findAllByText('This is missing.')).toHaveLength(2);
  const file = new File(['bytes'], 'rest.mp4', { type: 'video/mp4' });
  fireEvent.change(screen.getByLabelText('File'), { target: { files: [file] } });
  await type('Title', 'Rest');
  await press('Send');
  await isGone();
  expect(screen.getByText('All of it is there. It is being made ready.')).toBeTruthy();
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/videos/start', '/api/v1/videos/check']);
  expect(sent[0]?.input).toEqual({
    copy: { en: { title: 'Rest', description: '' } },
    bytes: 5,
    seconds: 60,
  });
  expect(held).toEqual([true, false]);
});

it('goes on with a file that was on its way, without asking for its title', async () => {
  const on = {
    video_id: 'vid_3',
    upload_url: 'https://u.example/1',
    until: '2027-01-05T19:00:00Z',
  };
  open('/videos/manage', desk, {
    lasting: { read: () => JSON.stringify(on), put: () => undefined, drop: () => undefined },
  });
  await press('Add a video');
  const file = new File(['bytes'], 'rest.mp4', { type: 'video/mp4' });
  fireEvent.change(await screen.findByLabelText('File'), { target: { files: [file] } });
  expect(await screen.findByText(/goes on where it stopped/)).toBeTruthy();
  expect(screen.queryByLabelText('Title')).toBeNull();
});

it('chooses for new videos, takes over old ones and removes one', async () => {
  const sent = open('/videos/manage', {
    ...desk,
    '/api/v1/videos/usual': {},
    '/api/v1/videos/bring-in': { count: 3 },
    '/api/v1/videos/remove': {},
  });
  await press('Change for new videos');
  const dialog = within(await screen.findByRole('dialog'));
  fireEvent.click(await dialog.findByLabelText('Ten classes'));
  await press('Save');
  await isGone();
  await press('Take over videos at Cloudflare');
  expect(await screen.findByText('3 videos taken over.')).toBeTruthy();
  await press('Remove: Rest');
  await pressLast('Remove');
  await isGone();
  expect(sent.map(({ input }) => input)).toEqual([
    { access: 'chosen', product_ids: ['prd_1'] },
    {},
    { video_id: 'vid_2' },
  ]);
});

it('says where an account is set up', async () => {
  open('/videos/manage', {
    ...desk,
    '/api/v1/videos/office': { ...kept, is_set_up: false, items: [] },
  });
  expect((await screen.findByRole('link', { name: 'Set it up' })).getAttribute('href')).toBe(
    '/settings/variables',
  );
  expect(screen.queryByRole('button', { name: 'Add a video' })).toBeNull();
});
