// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { draft, hub, instagram, planned } from '../../testing/harbour-posts.ts';
import { ana, alertText, LOST, open, press, refused, type } from '../../testing/screen.tsx';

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
  open('/marketing/posts', hub([planned]), { timeZone: 'Europe/Paris' });
  const day = await screen.findByRole('region', { name: /Thursday, January 7/ });
  const card = await within(day).findByRole('button', { name: /10:00\sAM Instagram/ });
  expect(card.textContent).toContain('Come to the bay');
  expect(screen.getByText('Times are in America/New_York.')).toBeTruthy();
  expect(screen.getAllByText('No posts')).toHaveLength(6);
});

it('writes a post with pictures in the order they were picked', async () => {
  const sent = open('/marketing/posts', { ...hub([]), '/api/v1/marketing/posts/create': {} });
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
  open('/marketing/posts', hub([], [{ ...draft, problems }]));
  expect(await screen.findByText(/1 thing to fix/)).toBeTruthy();
  await press('Good morning');
  expect(await screen.findByText(/2300 characters. 2200 are allowed/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve it' })).toBeNull();
  expect(screen.getByRole('button', { name: 'Change it' })).toBeTruthy();
});

it('approves a post for the time that was asked for', async () => {
  const taken = refused('daily_limit');
  const answers = { '/api/v1/marketing/posts/approve': [taken, {}] };
  const sent = open('/marketing/posts', { ...hub([], [waiting]), ...answers });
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
  const sent = open('/marketing/posts', { ...hub([], [draft]), ...answers });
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
  const sent = open('/marketing/posts', { ...hub([], [waiting]), ...done });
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
  const sent = open('/marketing/posts', { ...hub([], [due]), ...answers }, { copy });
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
  const sent = open('/marketing/posts', { ...hub([planned]), ...answers });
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
  open('/marketing/posts', { ...hub([], [draft]), '/api/v1/me': me });
  await press('Good morning');
  expect(await screen.findByRole('button', { name: 'Ask for approval' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Approve it' })).toBeNull();
});

it('leads to the channels while there are none', async () => {
  open('/marketing/posts', { ...hub([]), '/api/v1/marketing/channels': { items: [] } });
  await press('Write a post');
  expect(await screen.findByRole('link', { name: 'Go to the channels' })).toBeTruthy();
});

it('asks for another week', async () => {
  const calendar = '/api/v1/marketing/calendar';
  const next = `${calendar}?first_day=2027-01-11&last_day=2027-01-17`;
  const empty = { time_zone: 'America/New_York', plans: [], posts: [] };
  open('/marketing/posts', { ...hub([planned]), [next]: empty });
  expect(await screen.findByText('Come to the bay')).toBeTruthy();
  await press('Later week');
  expect(await screen.findByRole('heading', { name: /January 11/ })).toBeTruthy();
  await waitFor(() => {
    expect(screen.getAllByText('No posts')).toHaveLength(7);
  });
});

const drafts = '/api/v1/marketing/posts?state=draft';
const change = '/api/v1/marketing/posts/change';

it('keeps what was typed when the connection is lost and a colleague was faster', async () => {
  const theirs = { ...draft, version: 3, body: { ...draft.body, text: 'Good evening' } };
  const sent = open('/marketing/posts', {
    ...hub([]),
    [drafts]: [{ items: [draft] }, LOST, { items: [theirs] }],
    '/api/v1/marketing/channels': [{ items: [instagram] }, LOST],
    [change]: refused('changed_meanwhile'),
  });
  await press('Good morning');
  await press('Change it');
  await type('Text', 'Mine');
  await press('Save');
  expect(await alertText()).toContain('Someone else changed this');
  await press('Save');
  await waitFor(() => {
    expect(sent).toHaveLength(2);
  });
  // It is still about what this person saw, so nothing of the colleague is lost.
  expect(sent.map(({ input }) => input)).toMatchObject([
    { version: 2, body: { text: 'Mine' } },
    { version: 2, body: { text: 'Mine' } },
  ]);
  await press('Back');
  expect(await within(await screen.findByRole('dialog')).findByText('Good evening')).toBeTruthy();
});

it('shows no times before it knows the clock of the company', async () => {
  const lost = { '/api/v1/marketing/calendar': LOST };
  open('/marketing/posts', { ...hub([], [waiting]), ...lost }, { timeZone: 'Europe/Paris' });
  expect(await screen.findByRole('button', { name: 'Try again' })).toBeTruthy();
  expect(screen.queryByText('Good morning')).toBeNull();
});

it('shows every page of the drafts', async () => {
  const second = { ...draft, post_id: 'pos_9', body: { ...draft.body, text: 'An older one' } };
  open('/marketing/posts', {
    ...hub([]),
    [drafts]: { items: [draft], next: 'pos_1' },
    [`${drafts}&after=pos_1`]: { items: [second], next: null },
  });
  expect(await screen.findByRole('button', { name: 'An older one' })).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Good morning' })).toBeTruthy();
});

it('offers nothing for a post whose channel was removed', async () => {
  open('/marketing/posts', { ...hub([], [draft]), '/api/v1/marketing/channels': { items: [] } });
  await press('Good morning');
  expect(await screen.findByText(/its channel was removed/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Change it' })).toBeNull();
});

it('offers the next free time only where there are posting times', async () => {
  const channel = { ...instagram, posting_times: [] };
  open('/marketing/posts', {
    ...hub([], [draft]),
    '/api/v1/marketing/channels': { items: [channel] },
  });
  await press('Good morning');
  await press('Ask for approval');
  expect(await screen.findByRole('option', { name: 'At a time I choose' })).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'At the next free posting time' })).toBeNull();
});

it('lets the server refuse a year typed wrong', async () => {
  const answers = { '/api/v1/marketing/posts/move': {} };
  const sent = open('/marketing/posts', { ...hub([], [waiting]), ...answers });
  await press('Good morning');
  await press('Move it');
  await type('Day', '0027-01-07');
  await press('Move it');
  await isClosed();
  expect(sent.at(-1)?.input).toMatchObject({ when: { at: '2000-01-01T00:00:00Z' } });
});

it('speaks Spanish', async () => {
  open('/marketing/posts', hub([], [draft]), { language: 'es' });
  await press('Good morning');
  expect(await screen.findByText('Borrador · Una imagen')).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Pedir aprobación' })).toBeTruthy();
});

it('keeps a form open when a colleague has moved the post out of sight', async () => {
  open('/marketing/posts', {
    ...hub([]),
    [drafts]: [{ items: [draft] }, { items: [] }],
    [change]: refused('changed_meanwhile'),
  });
  await press('Good morning');
  await press('Change it');
  await type('Text', 'Mine');
  await press('Save');
  expect(await alertText()).toContain('Someone else changed this');
  await waitFor(() => {
    expect(screen.queryByRole('heading', { name: 'Draft', hidden: true })).toBeNull();
  });
  expect(screen.getByDisplayValue('Mine')).toBeTruthy();
  await press('Back');
  await isClosed();
});
