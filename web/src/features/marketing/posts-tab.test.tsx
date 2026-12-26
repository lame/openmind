// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { draft, hub, planned } from '../../testing/harbour-posts.ts';
import { ana, alertText, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const isClosed = () =>
  waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
const waiting = {
  ...draft,
  state: 'waiting_approval',
  publish_at: '2027-01-07T15:00:00Z',
} as const;

it('shows the posts of a week on the clock of the company', async () => {
  open('/marketing', hub([planned]), { timeZone: 'Europe/Paris' });
  const day = await screen.findByRole('region', { name: /Thursday, January 7/ });
  const card = await within(day).findByRole('button', { name: /10:00\sAM Instagram/ });
  expect(card.textContent).toContain('Come to the bay');
  expect(screen.getByText('Times are in America/New_York.')).toBeTruthy();
  expect(screen.getAllByText('No posts')).toHaveLength(6);
});

it('writes a post with pictures in the order they were picked', async () => {
  const sent = open('/marketing', { ...hub([]), '/api/v1/marketing/posts/create': {} });
  await press('Write a post');
  await type('What kind of post', 'carousel');
  await type('Text', 'Two of us');
  await press('Stretching');
  await press('Mats');
  await press('Save as a draft');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({
    channel_ids: ['cha_1'],
    kind: 'carousel',
    body: { text: 'Two of us', media: ['med_2', 'med_1'] },
  });
});

it('says what a draft still needs, and only then lets it be approved', async () => {
  const problems = [{ type: 'text_too_long', most: 2200, now: 2300 }] as const;
  open('/marketing', hub([], [{ ...draft, problems }]));
  expect(await screen.findByText(/1 thing to fix/)).toBeTruthy();
  await press('Good morning');
  expect(await screen.findByText(/2300 characters. 2200 are allowed/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve it' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Change it' })).toBeTruthy();
});

it('approves a post for the time that was asked for', async () => {
  const taken = refused('daily_limit');
  const answers = { '/api/v1/marketing/posts/approve': [taken, {}] };
  const sent = open('/marketing', { ...hub([], [waiting]), ...answers });
  await press('Good morning');
  await press('Approve it');
  expect(await screen.findByText(/^Asked for: Thursday, January 7, 10:00/)).toBeTruthy();
  await press('Approve it');
  expect(await alertText()).toContain('no more posts within a day');
  await press('Approve it');
  await isClosed();
  expect(sent.at(-1)?.input).toEqual({ post_id: 'pos_1', version: 2, when: null });
});

it('asks for approval at a time on the clock of the company', async () => {
  const answers = { '/api/v1/marketing/posts/ask-approval': {} };
  const sent = open('/marketing', { ...hub([], [draft]), ...answers });
  await press('Good morning');
  await press('Ask for approval');
  await type('When', 'at');
  await type('Day', '2027-07-01');
  await type('Time', '18:00');
  await press('Ask for approval');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({
    when: { type: 'at', at: '2027-07-01T22:00:00.000Z' },
  });
});

it('sends a post back, moves it and cancels it', async () => {
  const done = Object.fromEntries(
    ['send-back', 'move', 'cancel'].map((step) => [`/api/v1/marketing/posts/${step}`, {}]),
  );
  const sent = open('/marketing', { ...hub([], [waiting]), ...done });
  await press('Good morning');
  await press('Send it back');
  await type('What should change', 'Shorter, please');
  await press('Send it back');
  await isClosed();
  await press('Good morning');
  await press('Move it');
  await type('Time', '');
  await press('Move it');
  await isClosed();
  await press('Good morning');
  await press('Cancel the post');
  await press('Cancel the post');
  await isClosed();
  expect(sent.map(({ input }) => input)).toMatchObject([
    { note: 'Shorter, please' },
    // An empty time stays as it was.
    { when: { type: 'at', at: '2027-01-07T15:00:00.000Z' } },
    { post_id: 'pos_1', version: 2 },
  ]);
});

it('gives the words to post by hand, and notes that it is out', async () => {
  const copied: string[] = [];
  const copy = (text: string) => {
    copied.push(text);
    return Promise.resolve(copied.length > 1);
  };
  const answers = { '/api/v1/marketing/posts/mark-posted': {} };
  const due = { ...planned, state: 'reminded' } as const;
  const sent = open('/marketing', { ...hub([], [due]), ...answers }, { copy });
  await press('Come to the bay');
  await press('Copy the text');
  expect(await screen.findByText(/did not allow it/)).toBeTruthy();
  await press('Copy the text');
  expect(await screen.findByText('Copied.')).toBeTruthy();
  expect(copied).toEqual(['Come to the bay', 'Come to the bay']);
  const link = await screen.findByRole('link', { name: 'Download Mats' });
  expect(link.getAttribute('href')).toContain('med_1');
  await press('I have posted it');
  await type('Link to the post', 'https://example.com/p/1');
  await press('I have posted it');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({ link: 'https://example.com/p/1' });
});

it('changes a planned post, and shows it again', async () => {
  const answers = { '/api/v1/marketing/posts/change': {} };
  const sent = open('/marketing', { ...hub([planned]), ...answers });
  fireEvent.click(await screen.findByRole('button', { name: /Come to the bay/ }));
  await press('Change it');
  expect(await screen.findByText(/needs approval again/)).toBeTruthy();
  await type('Text', 'Come to the harbour');
  await press('Save');
  expect(await screen.findByRole('button', { name: 'Move it' })).toBeTruthy();
  expect(sent.at(-1)?.input).toMatchObject({
    kind: 'image',
    body: { text: 'Come to the harbour', media: ['med_1'] },
  });
});

it('lets a marketer ask, and not approve', async () => {
  const me = { ...ana, permissions: [{ permission: 'marketing.edit' }] };
  open('/marketing', { ...hub([], [draft]), '/api/v1/me': me });
  await press('Good morning');
  expect(await screen.findByRole('button', { name: 'Ask for approval' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve it' })).toBeNull();
});

it('leads to the channels while there are none', async () => {
  open('/marketing', { ...hub([]), '/api/v1/marketing/channels': { items: [] } });
  await press('Write a post');
  expect(await screen.findByRole('link', { name: 'Go to the channels' })).toBeTruthy();
});

it('goes to another week', async () => {
  open('/marketing', hub([planned]));
  await press('Later week');
  expect(await screen.findByRole('heading', { name: /January 11/ })).toBeTruthy();
});
