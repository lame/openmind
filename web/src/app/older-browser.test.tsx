// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, harbour, open, refused, remembers } from '../testing/screen.tsx';

afterEach(cleanup);

const old = refused('old_connection');
const TITLE = 'This browser needs an update';
const NOTE = '/api/v1/browsers/note';
const client = { ...harbour, connection: 'older' };

it('shows someone who is refused how to update, and nothing to type in', async () => {
  const sent = open('/sign-in', {
    '/api/instance': old,
    '/api/v1/me': old,
    '/api/v1/auth/sign-out': {},
  });
  expect(await screen.findByRole('heading', { name: TITLE })).toBeTruthy();
  expect(screen.getAllByRole('listitem')).toHaveLength(4);
  expect(screen.queryByRole('textbox')).toBeNull();
  expect(screen.queryByRole('link')).toBeNull();
  fireEvent.click(screen.getByRole('button', { name: 'Sign out on this browser' }));
  await waitFor(() => {
    expect(sent.map(({ path }) => path)).toEqual(['/api/v1/auth/sign-out']);
  });
  expect(await screen.findByRole('status')).toBeTruthy();
});

it('says that nobody is signed in to whoever was not', async () => {
  open('/sign-in', {
    '/api/instance': old,
    '/api/v1/me': old,
    '/api/v1/auth/sign-out': refused('needs_sign_in'),
  });
  fireEvent.click(await screen.findByRole('button', { name: 'Sign out on this browser' }));
  expect((await screen.findByRole('status')).textContent).toBe(
    'Nobody is signed in on this browser.',
  );
  expect(screen.queryByRole('alert')).toBeNull();
});

it('still lets someone stop our emails', async () => {
  open('/stop/made-up', { '/api/instance': old, '/api/v1/me': old });
  expect(await screen.findByRole('button', { name: 'Stop these emails' })).toBeTruthy();
  expect(screen.queryByRole('heading', { name: TITLE })).toBeNull();
});

it('warns a client, who can go on', async () => {
  open('/sign-in', { '/api/instance': client, '/api/v1/me': refused('needs_sign_in') });
  expect(await screen.findByRole('complementary', { name: TITLE })).toBeTruthy();
  expect((await screen.findAllByRole('textbox')).length).toBeGreaterThan(0);
  cleanup();
  open('/sign-in', { '/api/instance': harbour, '/api/v1/me': refused('needs_sign_in') });
  expect((await screen.findAllByRole('textbox')).length).toBeGreaterThan(0);
  expect(screen.queryByRole('complementary', { name: TITLE })).toBeNull();
});

it('counts a browser once a day, and once more after a sign-in', async () => {
  const lasting = remembers();
  const visit = async (me: unknown, day: string, times: number) => {
    const sent = open(
      '/prices',
      { '/api/instance': client, '/api/v1/me': me, [NOTE]: {} },
      { lasting, now: () => new Date(`${day}T14:00:00Z`) },
    );
    await screen.findByRole('complementary', { name: TITLE });
    await waitFor(() => {
      expect(lasting.read('browser_counted')).toContain(day);
    });
    await new Promise((done) => setTimeout(done, 20));
    expect(sent.filter(({ path }) => path === NOTE)).toHaveLength(times);
    cleanup();
  };
  const nobody = refused('needs_sign_in');
  await visit(nobody, '2027-01-05', 1);
  await visit(nobody, '2027-01-05', 0);
  await visit(ana, '2027-01-05', 1);
  await visit(ana, '2027-01-05', 0);
  await visit(ana, '2027-01-06', 1);
});
