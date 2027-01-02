// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { alertText, ana, open, press, pressLast, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const me = { ...ana, permissions: [{ permission: 'people.view' }, { permission: 'people.edit' }] };
const bea: Schemas['AccountLine'] = {
  person_id: 'per_5',
  given_name: 'Bea',
  family_name: 'Lee',
  email: 'bea@example.com',
  works_here: false,
  last_seen_at: '2027-01-04T14:00:00Z',
  signed_in: true,
  blocked: false,
};
const account: Schemas['Account'] = {
  person_id: 'per_5',
  emails: ['bea@example.com'],
  has_password: true,
  second_ways: ['authenticator'],
  services: ['google'],
  sessions: {
    items: [
      {
        session_id: 'ses_1',
        client: 'web',
        proof: 'password',
        created_at: '2027-01-04T14:00:00Z',
        last_seen_at: '2027-01-04T14:00:00Z',
        current: false,
      },
    ],
    sites: [],
  },
  last_seen_at: '2027-01-04T14:00:00Z',
  blocked: null,
  may_change: true,
};
const person = {
  person_id: 'per_5',
  details: { given_name: 'Bea', family_name: 'Lee', born_on: null },
  contacts: [],
  tag_ids: [],
  levels: [],
  guardians: [],
  dependents: [],
  is_staff: false,
  archived: false,
  version: 1,
};

const visit = (more: Record<string, unknown> = {}) =>
  open('/clients/per_5?part=account', {
    '/api/v1/me': me,
    '/api/v1/people/one': person,
    '/api/v1/accounts/one': account,
    '/api/v1/accounts/block': {},
    '/api/v1/accounts/allow': {},
    '/api/v1/accounts/sign-out': {},
    '/api/v1/accounts/reset-second-factor': {},
    ...more,
  });

it('lists who signs in, and who is kept out', async () => {
  const counts = { accounts: 7, signed_in: 3, blocked: 1 };
  open('/accounts', {
    '/api/v1/me': me,
    '/api/v1/accounts?show=recent&limit=200': { items: [bea], ...counts },
    '/api/v1/accounts?show=blocked&limit=200': {
      items: [{ ...bea, given_name: 'Cleo', signed_in: false, blocked: true }],
      ...counts,
    },
  });
  expect(await screen.findByRole('link', { name: 'Bea Lee' })).toBeTruthy();
  expect(screen.getByText(/7 can sign in · 3 are signed in now · 1 are kept out/)).toBeTruthy();
  fireEvent.change(screen.getByLabelText('Show'), { target: { value: 'blocked' } });
  expect(await screen.findByRole('link', { name: 'Cleo Lee' })).toBeTruthy();
  expect(screen.queryByRole('link', { name: 'Bea Lee' })).toBeNull();
});

it('shows how a client signs in, and keeps them out with a reason', async () => {
  const sent = visit();
  expect(
    await screen.findByText('bea@example.com, Password, Google, Authenticator app'),
  ).toBeTruthy();
  await press('Keep them out');
  expect(await screen.findByText(/bookings and passes stay/)).toBeTruthy();
  await type('Why', 'Someone else reads their email.');
  await pressLast('Keep them out');
  await screen.findByRole('button', { name: 'Keep them out' });
  expect(sent).toMatchObject([
    {
      path: '/api/v1/accounts/block',
      input: { person_id: 'per_5', reason: 'Someone else reads their email.' },
    },
  ]);
});

it('says what a lost phone means before it takes anything away', async () => {
  const sent = visit();
  await press('They lost their phone');
  expect(await screen.findByText(/really them who asks/)).toBeTruthy();
  expect(sent).toEqual([]);
  await press('Take them away');
  await screen.findByRole('button', { name: 'They lost their phone' });
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/accounts/reset-second-factor']);
});

it('asks for the email of a colleague who lost their phone', async () => {
  const sent = visit({ '/api/v1/people/one': { ...person, is_staff: true } });
  await press('They lost their phone');
  expect(await screen.findByText(/keep them out first/)).toBeTruthy();
  await type('The email they sign in with', 'bea@work.example');
  await press('Take them away');
  await screen.findByRole('button', { name: 'They lost their phone' });
  expect(sent).toMatchObject([
    {
      path: '/api/v1/accounts/reset-second-factor',
      input: { person_id: 'per_5', email: 'bea@work.example' },
    },
  ]);
});

it('says who keeps someone out, and lets them in again', async () => {
  const blocked = { reason: 'Asked for it.', by: 'Ana Diaz', at: '2027-01-04T14:00:00Z' };
  const sent = visit({ '/api/v1/accounts/one': { ...account, blocked } });
  expect(await screen.findByText(/Kept out by Ana Diaz.*Asked for it/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Keep them out' })).toBeNull();
  await press('Let them in again');
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/accounts/allow']);
});

it('offers nothing to who may not change it', async () => {
  visit({ '/api/v1/accounts/one': { ...account, may_change: false } });
  expect(await screen.findByText(/Only someone who gives roles/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Keep them out' })).toBeNull();
  cleanup();
  visit({ '/api/v1/me': { ...ana, permissions: [{ permission: 'people.view' }] } });
  expect(await screen.findByRole('heading', { name: 'What happened' })).toBeTruthy();
  expect(screen.queryByRole('heading', { name: 'Sign-in' })).toBeNull();
});

const own = {
  items: [
    {
      contact_point_id: 'cnt_1',
      address: { type: 'email', email: 'ana@example.com' },
      main: true,
      signs_in: true,
    },
  ],
  services: [],
};

it('stops another service from signing a person in', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/auth/emails': { ...own, services: ['google'] },
    '/api/v1/auth/services/remove': {},
  });
  expect(await screen.findByText(/also after you removed its address/)).toBeTruthy();
  await press('No longer sign in with Google');
  expect(sent).toMatchObject([
    { path: '/api/v1/auth/services/remove', input: { provider: 'google' } },
  ]);
});

it('adds an address of a person once they type its code', async () => {
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/auth/emails': own,
    '/api/v1/auth/emails/start': { challenge_id: 'cha_1', minutes: 10 },
    '/api/v1/auth/emails/finish': [refused('address_taken'), {}],
  });
  expect(await screen.findByText('ana@example.com')).toBeTruthy();
  // The only one stays.
  expect(screen.queryByRole('button', { name: /Remove ana@example.com/ })).toBeNull();
  await press('Add an address');
  await type('New address', 'ana@work.example');
  await press('Email me a code');
  expect(await screen.findByText(/ana@work.example/)).toBeTruthy();
  await type('Code', '1234 5678');
  await press('Add an address');
  expect(await alertText()).toMatch(/another record here/);
  await press('Add an address');
  expect(await screen.findByText('ana@example.com')).toBeTruthy();
  expect(sent.map(({ path }) => path)).toEqual([
    '/api/v1/auth/emails/start',
    '/api/v1/auth/emails/finish',
    '/api/v1/auth/emails/finish',
  ]);
});

it('signs a person out everywhere else', async () => {
  const [one] = account.sessions.items;
  const sent = open('/account', {
    '/api/v1/me': ana,
    '/api/v1/auth/emails': own,
    '/api/v1/auth/sessions': {
      items: [
        { ...one, current: true },
        { ...one, session_id: 'ses_2' },
      ],
      sites: [],
    },
    '/api/v1/auth/sessions/end-others': {},
  });
  await press('Sign out everywhere else');
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/auth/sessions/end-others']);
});
