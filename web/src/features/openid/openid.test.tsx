// @vitest-environment happy-dom
import { cleanup, screen } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { alertText, ana, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const asked = {
  client_id: 'sit_1',
  redirect_uri: 'https://www.example.com/auth/back',
  response_type: 'code',
  scope: 'openid email',
  state: '123',
  nonce: '456',
};
const back = 'https://www.example.com/auth/back?code=1&state=123';
const no = 'https://www.example.com/auth/back?error=access_denied&state=123';
const question = {
  type: 'ask',
  name: 'Our website',
  host: 'www.example.com',
  scopes: ['openid', 'email'],
  sign_in_again: false,
  refuse: no,
};
const answers = {
  '/api/v1/me': ana,
  '/api/v1/sites/openid/asked': question,
  '/api/v1/sites/openid/allow': { address: back },
};

/** Opens the page, and notes where the person is sent. */
function visit(more: Record<string, unknown> = {}, language: 'en' | 'es' = 'en') {
  const left: string[] = [];
  const leave = (to: string) => void left.push(to);
  const address = `/oidc/authorize?${new URLSearchParams(asked).toString()}`;
  const sent = open(address, { ...answers, ...more }, { leave, language });
  return { left, sent };
}

it('says what a website will see, and sends a person back only once they say so', async () => {
  const { left, sent } = visit();
  expect(await screen.findByRole('heading', { name: 'Sign in to www.example.com' })).toBeTruthy();
  expect(await screen.findByText(/You are signed in as Ana/)).toBeTruthy();
  expect(screen.getByText('Your email address')).toBeTruthy();
  expect(screen.queryByText('Your name and language')).toBeNull();
  expect([left, sent]).toEqual([[], []]);
  await press('Go on to www.example.com');
  expect(await screen.findByText(/on your way back/)).toBeTruthy();
  expect(sent).toMatchObject([{ path: '/api/v1/sites/openid/allow', input: { asked } }]);
  expect(left).toEqual([back]);
});

it('lets a person say no', async () => {
  const { left, sent } = visit();
  await press('Go back without signing in');
  expect([left, sent]).toEqual([[no], []]);
});

it('goes on by itself after someone signed in on this page', async () => {
  const { left, sent } = visit({
    '/api/v1/me': [refused('needs_sign_in'), ana],
    '/api/v1/auth/password/sign-in': { type: 'signed_in', needs_name: false },
  });
  expect(await screen.findByText(/you go back to the website/)).toBeTruthy();
  await press('Use a password');
  await type('Email', 'ana@example.com');
  await type('Password', 'three blue teapots');
  await press('Continue');
  expect(await screen.findByText(/on your way back/)).toBeTruthy();
  expect(sent.map(({ path }) => path)).toEqual([
    '/api/v1/auth/password/sign-in',
    '/api/v1/sites/openid/allow',
  ]);
  expect(left).toEqual([back]);
});

it('asks for a new sign-in if the website wants one', async () => {
  const { left } = visit({ '/api/v1/sites/openid/asked': { ...question, sign_in_again: true } });
  expect(await screen.findByText(/sign in once more/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Go on to/ })).toBeNull();
  expect(left).toEqual([]);
});

it('goes back at once if there is nothing to ask', async () => {
  const { left } = visit({ '/api/v1/sites/openid/asked': { type: 'go_back', address: no } });
  expect(await screen.findByText(/on your way back/)).toBeTruthy();
  expect(left).toEqual([no]);
});

it('sends nobody to an address that the studio has not listed', async () => {
  const { left } = visit({ '/api/v1/sites/openid/asked': refused('origin_not_listed') });
  expect(await screen.findByText(/has not added this website/)).toBeTruthy();
  expect(left).toEqual([]);
});

it('says why it did not work, and speaks Spanish', async () => {
  const { left } = visit({ '/api/v1/sites/openid/allow': refused('sign_in_blocked') }, 'es');
  await press('Seguir a www.example.com');
  expect(await alertText()).toMatch(/Habla con el estudio/);
  expect(left).toEqual([]);
});

function leaves(more: Record<string, unknown> = {}) {
  const left: string[] = [];
  const website = { name: 'Our website', address: 'https://www.example.com/bye' };
  const all = {
    '/api/v1/me': ana,
    '/api/v1/sites/openid/sign-out': website,
    '/api/v1/auth/sign-out': {},
    ...more,
  };
  const sent = open('/oidc/sign-out?client_id=sit_1', all, { leave: (to) => void left.push(to) });
  return { left, sent };
}

it('asks before it signs someone out here too', async () => {
  const { left, sent } = leaves();
  expect(await screen.findByText(/sign out here too/)).toBeTruthy();
  expect([left, sent]).toEqual([[], []]);
  await press('Sign out');
  expect(await screen.findByText(/signed out here/)).toBeTruthy();
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/auth/sign-out']);
  expect(left).toEqual(['https://www.example.com/bye']);
});

it('lets someone stay signed in here', async () => {
  const { left, sent } = leaves();
  await press('Back to Our website');
  expect([left, sent]).toEqual([['https://www.example.com/bye'], []]);
  cleanup();
  leaves({
    '/api/v1/me': refused('needs_sign_in'),
    '/api/v1/sites/openid/sign-out': { name: null, address: null },
  });
  expect(await screen.findByText(/signed out here/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Back/ })).toBeNull();
});

it('asks whoever came in by another tab, or was known only later', async () => {
  const { left, sent } = visit({
    '/api/v1/me': [refused('needs_sign_in'), ana],
    '/api/v1/auth/email/start': { challenge_id: 'cha_1', minutes: 10 },
  });
  // Then who they are is read again, and meanwhile they signed in elsewhere in this browser.
  await type('Email', 'ana@example.com');
  await press('Email me a code');
  expect(await screen.findByText(/You are signed in as Ana/)).toBeTruthy();
  expect(left).toEqual([]);
  expect(sent.map(({ path }) => path)).toEqual(['/api/v1/auth/email/start']);
});
