// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const passkey = { credential_id: 'k1', label: 'My phone', created_at: '2027-01-05T14:00:00Z' };
const session = {
  session_id: 'ses_1',
  client: 'web',
  proof: 'password',
  created_at: '2027-01-05T14:00:00Z',
  last_seen_at: '2027-01-05T14:00:00Z',
  current: true,
};

it('adds an authenticator app and shows the recovery codes once', async () => {
  const answers = {
    '/api/v1/me': [ana, ana, { ...ana, second_ways: ['authenticator'] }],
    '/api/v1/auth/authenticator/start': {
      secret: 'ABCD EFGH',
      address: 'otpauth://totp/x?secret=ABCDEFGH',
    },
    '/api/v1/auth/authenticator/confirm': { codes: ['aaaa-1111', 'bbbb-2222'] },
  };
  const sent = open('/account', answers);
  await press('Add an authenticator app');
  expect(await screen.findByRole('img', { name: /QR code/ })).toBeTruthy();
  expect(screen.getByText('ABCD EFGH')).toBeTruthy();
  await type('Code from the app', '123456');
  await press('Turn it on');
  expect(await screen.findByText('aaaa-1111')).toBeTruthy();
  expect(await screen.findByText('It is on.')).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ code: '123456' });
});

it('adds and removes a passkey', async () => {
  const made = { client_data: 'a', authenticator_data: 'b', public_key: 'c' };
  const passkeys = {
    works: true,
    use: () => Promise.resolve(null),
    make: () => Promise.resolve(made),
  };
  const answers = {
    '/api/v1/me': ana,
    '/api/v1/auth/passkeys': { items: [passkey] },
    '/api/v1/auth/passkeys/start': { challenge_id: 'cha_1' },
    '/api/v1/auth/passkeys/finish': { codes: [] },
    '/api/v1/auth/passkeys/remove': {},
  };
  const sent = open('/account', answers, { passkeys });
  await type('What to call this device', 'My phone');
  await press('Add a passkey');
  await screen.findByText('My phone');
  await press('Remove');
  expect(sent.map(({ input }) => input)).toEqual([
    {},
    { challenge_id: 'cha_1', label: 'My phone', ...made },
    { credential_id: 'k1' },
  ]);
});

it('signs another browser out, but not this one', async () => {
  const other = { ...session, session_id: 'ses_2', client: 'ios', current: false };
  const answers = {
    '/api/v1/me': ana,
    '/api/v1/auth/sessions': { items: [session, other] },
    '/api/v1/auth/sessions/end': {},
  };
  const sent = open('/account', answers);
  expect(await screen.findByText('This device')).toBeTruthy();
  await press('Sign out there');
  expect(sent[0]?.input).toEqual({ session_id: 'ses_2' });
});
