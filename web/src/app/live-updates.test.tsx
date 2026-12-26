// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { bay, manager, office } from '../testing/harbour-week.ts';
import { ana, open, press, refused } from '../testing/screen.tsx';

afterEach(cleanup);

const session = (client: string) => ({
  items: [
    {
      session_id: 'aus_1',
      client,
      current: false,
      proof: 'email_code',
      created_at: '2027-01-01T12:00:00Z',
      last_seen_at: '2027-01-01T12:00:00Z',
    },
  ],
});

it('shows what changed elsewhere, without a press', async () => {
  const told: (() => void)[] = [];
  const listen = (onChange: () => void) => {
    told.push(onChange);
    return () => undefined;
  };
  const sessions = [session('web'), session('ios')];
  open('/account', { '/api/v1/me': ana, '/api/v1/auth/sessions': sessions }, { listen });
  expect(await screen.findByText('Browser')).toBeTruthy();
  told.at(-1)?.();
  expect(await screen.findByText('iPhone or iPad')).toBeTruthy();
});

it('does not let an open form undo what a colleague changed meanwhile', async () => {
  const told: (() => void)[] = [];
  const listen = (onChange: () => void) => {
    told.push(onChange);
    return () => undefined;
  };
  const renamed = { ...bay, studio: { ...bay.studio, name: 'Harbour' }, version: 9 };
  const answers = {
    ...office,
    '/api/v1/me': manager,
    '/api/v1/places': [{ items: [bay] }, { items: [renamed] }],
    '/api/v1/studios/change': refused('changed_meanwhile'),
  };
  const sent = open('/settings/studios', answers, { listen });
  fireEvent.click((await screen.findAllByRole('button', { name: 'Change' }))[0] ?? document.body);
  told.at(-1)?.();
  expect(await screen.findAllByRole('heading', { name: 'Harbour' })).not.toEqual([]);
  await press('Save');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ studio_id: 'stu_1', version: bay.version });
  });
});

it('does not listen for a visitor', async () => {
  const listen = () => {
    throw new Error('a visitor has nothing to hear');
  };
  open('/sign-in', {}, { listen });
  expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeTruthy();
});
