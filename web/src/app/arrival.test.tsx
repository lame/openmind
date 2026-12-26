// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { browser } from '../platform/browser.ts';
import { createMemoryHistory } from '@tanstack/react-router';
import { ana, keeper, LOST, open, refused } from '../testing/screen.tsx';

import { takeArrival } from './arrival.ts';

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

it('takes the tags out of the address, so opening it again is no new arrival', () => {
  const kept = keeper();
  const history = createMemoryHistory({
    initialEntries: ['/?day=2027-01-05&utm_campaign=spring&utm_source=email&utm_term=x#top'],
  });
  takeArrival(history, kept);
  expect(history.location.href).toBe('/?day=2027-01-05#top');
  expect(kept.take('came_from')).toBe('utm_campaign=spring&utm_source=email&utm_medium=');
  takeArrival(history, kept);
  expect(kept.take('came_from')).toBeNull();
});

it('tells it again when the server was busy', async () => {
  const kept = keeper();
  const busy = refused('unavailable');
  const sent = open(tagged, { '/api/v1/me': ana, [NOTE]: busy }, { kept });
  await waitFor(() => {
    expect(sent).toHaveLength(1);
  });
  await waitFor(() => {
    expect(kept.take('came_from')).toContain('utm_campaign=january-launch');
  });
});

it('opens in a browser that keeps nothing', async () => {
  const no = () => {
    throw new Error('storage is blocked');
  };
  vi.stubGlobal('sessionStorage', { setItem: no, getItem: no, removeItem: no });
  open(tagged, { '/api/v1/me': ana, [NOTE]: {} }, { kept: browser.kept });
  expect(await screen.findByRole('link', { name: 'Your account' })).toBeTruthy();
  vi.unstubAllGlobals();
});

it('keeps a discount code for later, also without a plan, but nothing that can be none', () => {
  const kept = keeper();
  const history = createMemoryHistory({ initialEntries: ['/?day=1&discount=SUMMER-10#top'] });
  takeArrival(history, kept);
  expect(history.location.href).toBe('/?day=1#top');
  expect(kept.take('discount')).toBe('SUMMER-10');
  const odd = createMemoryHistory({ initialEntries: ['/?discount=%3Cb%3E'] });
  takeArrival(odd, kept);
  expect(odd.location.href).toBe('/');
  expect(kept.take('discount')).toBeNull();
});
