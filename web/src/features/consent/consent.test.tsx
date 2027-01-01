// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, harbour, keeper, open, press, refused, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const asked = {
  client_id: 'https://assistant.example/client.json',
  redirect_uri: 'https://assistant.example/back',
  response_type: 'code',
  scope: 'read_studio draft',
  state: '123',
  code_challenge: 'a-challenge',
  code_challenge_method: 'S256',
  resource: 'https://studio.example/mcp',
};
const address = `/oauth/authorize?${new URLSearchParams(asked).toString()}`;
const info: Schemas['AccessAsked'] = {
  type: 'ask',
  program: 'Helper',
  site: 'assistant.example',
  is_built_in: false,
  returns_to: { type: 'site', host: 'assistant.example' },
  scopes: ['read_studio', 'draft'],
  refuse_address: 'https://assistant.example/back?error=access_denied',
};
const answers = {
  '/api/v1/me': ana,
  '/api/v1/agents/asked': info,
  '/api/v1/agents/allow': { address: 'https://assistant.example/back?code=1' },
};
/** Opens the page, and notes where the person is sent. */
function visit(more: Record<string, unknown> = {}) {
  const left: string[] = [];
  const leave = (to: string) => void left.push(to);
  const sent = open(address, { ...answers, ...more }, { leave });
  return { left, sent };
}

it('says who asks, and gives only what the person picks', async () => {
  const { left, sent } = visit();
  expect(await screen.findByRole('heading', { name: 'Helper wants to act for you' })).toBeTruthy();
  expect(screen.getAllByRole('definition').map((one) => one.textContent)).toEqual([
    'assistant.example',
    'assistant.example',
  ]);
  fireEvent.click(await screen.findByLabelText(/^See the schedule/));
  await type('For how long', '30');
  await press('Allow');
  expect(await screen.findByText(/You can go back to the program/)).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ asked, scopes: ['draft'], days: 30 });
  expect(left).toEqual(['https://assistant.example/back?code=1']);
});

it('sends a person who says no back, and nothing to the server', async () => {
  const { left, sent } = visit();
  await press('No');
  expect(left).toEqual(['https://assistant.example/back?error=access_denied']);
  expect(sent).toEqual([]);
});

it('sends nobody away by itself when a program asks in a wrong way', async () => {
  const back = 'https://assistant.example/back?error=invalid_request';
  const { left } = visit({ '/api/v1/agents/asked': { type: 'back', address: back } });
  expect(await screen.findByText(/did not ask in the right way/)).toBeTruthy();
  expect(left).toEqual([]);
  await press('Go back to it');
  expect(left).toEqual([back]);
});

it('asks someone who works here for the second factor first, and comes back', async () => {
  const held = { ...ana, needs_second_factor: true, second_ways: ['authenticator' as const] };
  visit({
    '/api/v1/me': [held, { ...held, needs_second_factor: false }],
    '/api/v1/auth/second-step/start': { challenge_id: 'cha_1', ways: ['authenticator'] },
    '/api/v1/auth/second-step/finish': { type: 'signed_in', person_id: 'per_1', needs_name: false },
  });
  expect(await screen.findByText(/show your second factor first/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Allow' })).toBeNull();
  fireEvent.click(screen.getByRole('link', { name: 'Continue' }));
  await type('Code from your authenticator app', '123456');
  await press('Continue');
  expect(await screen.findByRole('heading', { name: 'Helper wants to act for you' })).toBeTruthy();
});

it('says when a program is unknown', async () => {
  visit({ '/api/v1/agents/asked': refused('unknown_program') });
  expect(await screen.findByText(/does not say who it is/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Allow' })).toBeNull();
});

it('comes back to the question after a sign-in with another service', async () => {
  const kept = keeper();
  open(
    address,
    {
      '/api/instance': { ...harbour, sign_in_with: [{ provider: 'google', name: 'Google' }] },
      '/api/v1/auth/outside/start': {
        challenge_id: 'cha_1',
        address: 'https://accounts.example',
        browser_secret: 'secret',
      },
    },
    { kept },
  );
  await press('Continue with Google');
  await waitFor(() => {
    expect(kept.take('outside-sign-in')).toBe('secret');
  });
  expect(kept.take('go-on')).toBe(address);
});

it('lets someone new say their name before they choose', async () => {
  const nameless = { ...ana, given_name: '', family_name: '' };
  visit({
    '/api/v1/me': [refused('needs_sign_in'), nameless, ana],
    '/api/v1/auth/password/sign-in': { type: 'signed_in', person_id: 'per_1', needs_name: true },
    '/api/v1/me/update': {},
  });
  await press('Use a password');
  await type('Email', 'ana@example.com');
  await type('Password', 'two words');
  await press('Continue');
  // The page has asked again who they are, and shows this step in place of the sign-in.
  const first = await screen.findByLabelText('First name');
  await waitFor(() => {
    expect(first.isConnected).toBe(false);
  });
  await type('First name', 'Ana');
  expect(screen.queryByRole('button', { name: 'Allow' })).toBeNull();
  await press('Continue');
  expect(await screen.findByRole('button', { name: 'Allow' })).toBeTruthy();
});

it('shows the code of a program that has no browser', async () => {
  const code = 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM';
  open(`/oauth/code?code=${code}&iss=https%3A%2F%2Fstudio.example`, answers);
  expect(await screen.findByText(code)).toBeTruthy();
  expect(screen.getByText(/Give it to nobody who asked you for it/)).toBeTruthy();
});

it.each(['error=access_denied', 'code=curl%20thief.example'])(
  'has no code for %s',
  async (said) => {
    open(`/oauth/code?${said}`, answers);
    expect(await screen.findByRole('heading', { name: 'There is no code' })).toBeTruthy();
  },
);

it('says that our own tool needs no one to add it', async () => {
  const own = { ...info, site: null, is_built_in: true, returns_to: { type: 'shown_code' } };
  visit({ '/api/v1/agents/asked': own });
  expect(await screen.findByText(/It says it is the Openmind command line tool/)).toBeTruthy();
  expect(screen.getByText(/a page with a code/)).toBeTruthy();
});
