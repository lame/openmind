// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const STOP = '/api/v1/marketing-emails/stop';

it('stops the emails only when the person asks, without signing in', async () => {
  const sent = open('/stop/per_1.abc', { [STOP]: {} });
  expect(await screen.findByText(/about your own bookings still come/)).toBeTruthy();
  expect(sent).toEqual([]);
  await press('Stop these emails');
  expect(await screen.findByText(/No more news and offers will come/)).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([{ token: 'per_1.abc' }]);
  expect(screen.queryByRole('button', { name: 'Stop these emails' })).toBeNull();
});

it('says so when the link is not whole', async () => {
  open('/stop/per_1', { [STOP]: refused('not_found') }, { language: 'es' });
  await press('No quiero más de estos correos');
  expect(await alertText()).toBeTruthy();
  expect(screen.getByText(/en tu cuenta/)).toBeTruthy();
});
