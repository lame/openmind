// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, keeper, LOST, open, refused } from '../testing/screen.tsx';

afterEach(cleanup);

const NOTE = '/api/v1/me/arrivals/note';
const tagged = '/?utm_source=instagram&utm_medium=social&utm_campaign=january-launch';
const january = { campaign: 'january-launch', source: 'instagram', medium: 'social' };

it('tells which plan brought someone who is signed in, once', async () => {
  const kept = keeper();
  const sent = open(tagged, { '/api/v1/me': ana, [NOTE]: {} }, { kept });
  await waitFor(() => {
    expect(sent.map(({ path, input }) => ({ path, input }))).toEqual([
      { path: NOTE, input: january },
    ]);
  });
  expect(kept.take('came_from')).toBeNull();
});

it('says nothing about a visitor, and tells it after they signed in', async () => {
  const kept = keeper();
  const visitor = open(tagged, { '/api/v1/me': refused('needs_sign_in') }, { kept });
  expect(await screen.findByRole('link', { name: 'Sign in' })).toBeTruthy();
  expect(visitor).toEqual([]);
  cleanup();
  // Back from another site, where they signed in.
  const sent = open('/account', { '/api/v1/me': ana, [NOTE]: {} }, { kept });
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual(january);
  });
});

it('keeps it when the connection was lost, and says nothing without a plan', async () => {
  const kept = keeper();
  const sent = open(tagged, { '/api/v1/me': ana, [NOTE]: LOST }, { kept });
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  cleanup();
  const again = open('/account?utm_source=x', { '/api/v1/me': ana, [NOTE]: {} }, { kept });
  await waitFor(() => {
    expect(again.map(({ input }) => input)).toEqual([january]);
  });
  cleanup();
  const never = open('/account?utm_source=x', { '/api/v1/me': ana, [NOTE]: {} }, { kept });
  expect(await screen.findByRole('link', { name: 'Your account' })).toBeTruthy();
  expect(never).toEqual([]);
});
