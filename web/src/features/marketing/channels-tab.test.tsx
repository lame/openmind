// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { hub } from '../../testing/harbour-posts.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const at = (step: string) => `/api/v1/marketing/channels/${step}`;

it('adds a channel for one studio', async () => {
  const sent = open('/marketing/channels', { ...hub([]), [at('create')]: {} });
  await press('Add a channel');
  await type('Network', 'tiktok');
  await type('Name', 'bay');
  await type('Speaks for', 'stu_1');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      network: 'tiktok',
      name: 'bay',
      link: null,
      studio_id: 'stu_1',
    });
  });
});

it('adds posting times to those that are there, and takes one away', async () => {
  const sent = open('/marketing/channels', { ...hub([]), [at('set-posting-times')]: {} });
  await press('Add posting times');
  fireEvent.click(await screen.findByLabelText('Monday'));
  fireEvent.click(await screen.findByLabelText('Friday'));
  await type('Time', '09:30');
  await press('Save');
  await waitFor(() => {
    expect(screen.queryByRole('dialog', { hidden: true })).toBeNull();
  });
  fireEvent.click(await screen.findByRole('button', { name: /Remove Monday/ }));
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      {
        channel_id: 'cha_1',
        posting_times: [
          { weekday: 'monday', time: '09:30' },
          { weekday: 'friday', time: '09:30' },
        ],
      },
      { channel_id: 'cha_1', posting_times: [] },
    ]);
  });
});

it('changes and removes a channel', async () => {
  const sent = open('/marketing/channels', {
    ...hub([]),
    [at('change')]: {},
    [at('archive')]: {},
  });
  await press('Change');
  await type('Name', 'harbour');
  await press('Save');
  await press('Remove the channel');
  await waitFor(() => {
    expect(sent.map(({ input }) => input)).toEqual([
      { channel_id: 'cha_1', name: 'harbour', link: null, version: 3 },
      { channel_id: 'cha_1' },
    ]);
  });
});

it('offers a marketer of one studio only that studio', async () => {
  const me = { ...ana, permissions: [{ permission: 'marketing.edit', studio_id: 'stu_1' }] };
  const none = { items: [] };
  open('/marketing/channels', {
    ...hub([]),
    '/api/v1/me': me,
    '/api/v1/marketing/channels': none,
  });
  await press('Add a channel');
  expect(await screen.findByRole('option', { name: 'Bay' })).toBeTruthy();
  expect(screen.queryByRole('option', { name: 'The whole company' })).toBeNull();
});

it('takes posting times for every day where none is picked', async () => {
  const sent = open('/marketing/channels', { ...hub([]), [at('set-posting-times')]: {} });
  await press('Add posting times');
  await type('Time', '18:00');
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ posting_times: { length: 8 } });
  });
});
