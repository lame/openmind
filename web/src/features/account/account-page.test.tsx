// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { draft, hub } from '../../testing/harbour-posts.ts';
import {
  alertText,
  ana,
  harbour,
  LOST,
  noPasskeys,
  open,
  press,
  pressLast,
  type,
} from '../../testing/screen.tsx';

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

it('replaces the authenticator app by starting again and confirming the new one', async () => {
  const on = { ...ana, second_ways: ['authenticator' as const] };
  const sent = open('/account', {
    '/api/v1/me': on,
    '/api/v1/auth/authenticator/start': {
      secret: 'WXYZ 1234',
      address: 'otpauth://totp/y?secret=WXYZ1234',
    },
    '/api/v1/auth/authenticator/confirm': { codes: [] },
  });
  expect(await screen.findByText('It is on.')).toBeTruthy();
  await press('Use another phone or app');
  expect(
    await screen.findByText('The old app keeps working until you confirm the new one.'),
  ).toBeTruthy();
  expect(await screen.findByRole('img', { name: /QR code/ })).toBeTruthy();
  expect(screen.getByText('WXYZ 1234')).toBeTruthy();
  await type('Code from the app', '654321');
  await press('Turn it on');
  expect(await screen.findByText('It is on.')).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([{}, { code: '654321' }]);
});

it('goes back to the old app when someone changes their mind', async () => {
  const on = { ...ana, second_ways: ['authenticator' as const] };
  open('/account', {
    '/api/v1/me': on,
    '/api/v1/auth/authenticator/start': {
      secret: 'WXYZ 1234',
      address: 'otpauth://totp/y?secret=WXYZ1234',
    },
  });
  await press('Use another phone or app');
  expect(await screen.findByText('WXYZ 1234')).toBeTruthy();
  await press('Cancel');
  expect(await screen.findByText('It is on.')).toBeTruthy();
  expect(screen.queryByText('WXYZ 1234')).toBeNull();
});

it('keeps the recovery codes shown when a replacement app sends none', async () => {
  const on = { ...ana, second_ways: ['authenticator' as const] };
  open('/account', {
    '/api/v1/me': on,
    '/api/v1/auth/recovery-codes/renew': { codes: ['cccc-3333'] },
    '/api/v1/auth/authenticator/start': {
      secret: 'WXYZ 1234',
      address: 'otpauth://totp/y?secret=WXYZ1234',
    },
    '/api/v1/auth/authenticator/confirm': { codes: [] },
  });
  await press('Make new recovery codes');
  expect(await screen.findByText('cccc-3333')).toBeTruthy();
  await press('Use another phone or app');
  await type('Code from the app', '654321');
  await press('Turn it on');
  expect(await screen.findByText('It is on.')).toBeTruthy();
  expect(screen.getByText('cccc-3333')).toBeTruthy();
});

it('keeps the recovery codes shown when a new passkey sends none', async () => {
  const made = { client_data: 'a', authenticator_data: 'b', public_key: 'c' };
  const passkeys = { ...noPasskeys, works: true, make: () => Promise.resolve(made) };
  const on = { ...ana, second_ways: ['authenticator' as const] };
  open(
    '/account',
    {
      '/api/v1/me': on,
      '/api/v1/auth/recovery-codes/renew': { codes: ['cccc-3333'] },
      '/api/v1/auth/passkeys/start': { challenge_id: 'cha_1' },
      '/api/v1/auth/passkeys/finish': { codes: [] },
    },
    { passkeys },
  );
  await press('Make new recovery codes');
  expect(await screen.findByText('cccc-3333')).toBeTruthy();
  await type('What to call this device', 'My phone');
  await press('Add a passkey');
  await waitFor(() => {
    expect(screen.getByLabelText<HTMLInputElement>('What to call this device').value).toBe('');
  });
  expect(screen.getByText('cccc-3333')).toBeTruthy();
});

it('says at once why a new password is not good enough', async () => {
  const sent = open('/account', { '/api/v1/me': ana, '/api/v1/auth/password/set': {} });
  const leave = async (password: string) => {
    await type('New password', password);
    fireEvent.blur(screen.getByLabelText('New password'));
  };
  await leave('short');
  expect(await screen.findByText('At least 10 letters are needed.')).toBeTruthy();
  await leave('2027 0108 2027');
  expect(await screen.findByText(/Too many people use this one/)).toBeTruthy();
  await leave('three blue teapots');
  expect(screen.queryByText(/Too many people use this one/)).toBeNull();
  expect(sent).toEqual([]);
});

it('adds and removes a passkey', async () => {
  const made = { client_data: 'a', authenticator_data: 'b', public_key: 'c' };
  const told: unknown[] = [];
  const passkeys = {
    ...noPasskeys,
    works: true,
    make: () => Promise.resolve(made),
    tellKept: (...what: unknown[]) => {
      told.push(what);
      return Promise.resolve();
    },
  };
  const answers = {
    '/api/v1/me': ana,
    '/api/v1/auth/passkeys': [
      { site: 'x.example', items: [passkey] },
      { site: 'x.example', items: [passkey] },
      { site: 'x.example', items: [passkey] },
      { site: 'x.example', items: [] },
    ],
    '/api/v1/auth/passkeys/start': { challenge_id: 'cha_1' },
    '/api/v1/auth/passkeys/finish': { codes: [] },
    '/api/v1/auth/passkeys/remove': {},
  };
  const sent = open('/account', answers, { passkeys });
  await type('What to call this device', 'My phone');
  await press('Add a passkey');
  await screen.findByText('My phone');
  await press('Remove: My phone');
  await screen.findByText(/no longer sign in with it/);
  await pressLast('Remove');
  await waitFor(() => {
    expect(told.at(-1)).toEqual(['x.example', 'per_1', []]);
  });
  expect(told[0]).toEqual(['x.example', 'per_1', ['k1']]);
  expect(sent.map(({ input }) => input)).toEqual([
    {},
    { challenge_id: 'cha_1', label: 'My phone', ...made },
    { credential_id: 'k1' },
  ]);
});

it('tells the device no list while a new passkey is on its way to the server', async () => {
  const tellKept = vi.fn(() => Promise.resolve());
  let before = -1;
  const make = () => {
    before = tellKept.mock.calls.length;
    return Promise.resolve({ client_data: 'a', authenticator_data: 'b', public_key: null });
  };
  open(
    '/account',
    {
      '/api/v1/me': ana,
      '/api/v1/auth/passkeys': { site: 'x.example', items: [] },
      '/api/v1/auth/passkeys/start': { challenge_id: 'cha_1' },
      '/api/v1/auth/passkeys/finish': LOST,
    },
    { passkeys: { ...noPasskeys, works: true, make, tellKept } },
  );
  await type('What to call this device', 'My phone');
  await press('Add a passkey');
  expect(await alertText()).toContain('no connection');
  // A lost answer makes every list be read again.
  expect(tellKept.mock.calls).toHaveLength(before);
});

it('forgets what someone read once they sign out', async () => {
  const permissions = [{ permission: 'people.view', studio_id: null }];
  const dee = { person_id: 'per_5', given_name: 'Dee', family_name: '', state: 'active' };
  open('/clients', {
    '/api/v1/me': { ...ana, permissions },
    '/api/v1/people': [{ items: [dee], next: null }, LOST],
    '/api/v1/tags': { items: [] },
    '/api/v1/client-levels': { items: [] },
    '/api/v1/auth/sign-out': {},
  });
  expect(await screen.findByText('Dee')).toBeTruthy();
  await press('Ana');
  fireEvent.click(await screen.findByRole('link', { name: 'Your account' }));
  await press('Sign out');
  await waitFor(() => {
    expect(screen.queryByRole('button', { name: 'Sign out' })).toBeNull();
  });
  fireEvent.click(await screen.findByRole('link', { name: 'Clients' }));
  await waitFor(() => {
    expect(screen.getAllByRole('alert').map((one) => one.textContent)).toEqual([
      expect.stringContaining('no connection'),
    ]);
  });
  expect(screen.queryByText('Dee')).toBeNull();
});

it('signs another browser out, but not this one', async () => {
  const other = { ...session, session_id: 'ses_2', client: 'ios', current: false };
  const answers = {
    '/api/v1/me': ana,
    '/api/v1/auth/sessions': { items: [session, other], sites: [] },
    '/api/v1/auth/sessions/end': {},
  };
  const sent = open('/account', answers);
  expect(await screen.findByText('This device')).toBeTruthy();
  await press('Sign out there');
  expect(sent[0]?.input).toEqual({ session_id: 'ses_2' });
});

it('signs out of a website of the studio', async () => {
  const site = {
    site_session_id: 'sis_1',
    host: 'www.example.com',
    created_at: '2026-01-05T15:00:00Z',
    expires_at: '2026-02-04T15:00:00Z',
  };
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/auth/sessions': { items: [session], sites: [site] },
    '/api/v1/auth/sessions/end-on-site': {},
  });
  expect(await screen.findByText('www.example.com')).toBeTruthy();
  await press('Sign out of it');
  expect(sent[0]?.input).toEqual({ site_session_id: 'sis_1' });
});

it('keeps nothing on the screen after signing out, also without a connection', async () => {
  const answers = { '/api/v1/me': [ana, LOST], '/api/v1/auth/sign-out': {} };
  open('/account', { ...answers, '/api/v1/auth/sessions': { items: [session], sites: [] } });
  await press('Sign out');
  await waitFor(() => {
    expect(screen.queryByRole('link', { name: 'Your account' })).toBeNull();
  });
});

it('keeps what is read after a step at the sign-in, also when it says the same', async () => {
  const other = { ...session, session_id: 'ses_2', current: false };
  const me = { ...ana, permissions: [{ permission: 'marketing.edit' }] };
  open('/account', {
    ...hub([], [draft]),
    '/api/instance': [harbour, harbour, LOST],
    '/api/v1/me': [me, me, LOST],
    '/api/v1/auth/sessions': { items: [session, other], sites: [] },
    '/api/v1/auth/sessions/end': {},
    '/api/v1/marketing/posts/cancel': {},
  });
  await press('Sign out there');
  await screen.findByRole('button', { name: 'Sign out there', busy: false });
  fireEvent.click(await screen.findByRole('link', { name: 'Marketing' }));
  fireEvent.click(await screen.findByRole('link', { name: 'Posts' }));
  await press('Good morning');
  await press('Cancel the post');
  await press('Cancel the post');
  expect(await screen.findByText(/may be out of date/)).toBeTruthy();
  expect((await screen.findAllByRole('link', { name: 'Marketing' })).length).toBeGreaterThan(0);
});
