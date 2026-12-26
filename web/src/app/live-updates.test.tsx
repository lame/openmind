// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open } from '../testing/screen.tsx';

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

it('does not listen for a visitor', async () => {
  const listen = () => {
    throw new Error('a visitor has nothing to hear');
  };
  open('/sign-in', {}, { listen });
  expect(await screen.findByRole('heading', { name: 'Sign in' })).toBeTruthy();
});
