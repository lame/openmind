// @vitest-environment happy-dom
import { cleanup, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import { ana, harbour, noPasskeys, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const held = { ...ana, needs_second_factor: true };
const done = {
  ...ana,
  needs_second_factor: false,
  permissions: [{ permission: 'people.view' as const }],
};
const withFactor = { ...held, second_ways: ['authenticator' as const] };
const started = { secret: 'ABCD EFGH', address: 'otpauth://totp/x?secret=ABCDEFGH' };
const second = { challenge_id: 'cha_2', ways: ['authenticator' as const] };
const signedIn = { type: 'signed_in', person_id: 'per_1', needs_name: false };

it('adds an app, keeps the codes while me changes, and goes on when kept', async () => {
  const copy = vi.fn(() => Promise.resolve(true));
  const sent = open(
    '/staff-side?to=%2Ftoday',
    {
      '/api/v1/me': [held, held, done],
      '/api/v1/auth/authenticator/start': started,
      '/api/v1/auth/authenticator/confirm': { codes: ['aaaa-1111', 'bbbb-2222'] },
    },
    { copy },
  );
  expect(await screen.findByText(/People who work here use two ways/)).toBeTruthy();
  expect(screen.queryByRole('heading', { name: 'Passkeys' })).toBeNull();
  await press('Add an authenticator app');
  expect(await screen.findByRole('img', { name: /QR code/ })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Later' })).toBeTruthy();
  await type('Code from the app', '123456');
  await press('Turn it on');
  expect(await screen.findByText('aaaa-1111')).toBeTruthy();
  expect(screen.getByText('bbbb-2222')).toBeTruthy();
  await press('Copy all the codes');
  await waitFor(() => {
    expect(copy).toHaveBeenCalledWith('aaaa-1111\nbbbb-2222');
  });
  expect(await screen.findByText('Copied.')).toBeTruthy();
  // The person was read again, which the menu shows, while the codes stay.
  expect(await screen.findByRole('link', { name: 'Clients' })).toBeTruthy();
  expect(screen.getByText('aaaa-1111')).toBeTruthy();
  await press('I have kept them');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ code: '123456' });
});

it('offers no way on before the codes are there', async () => {
  let answer: (all: unknown) => void = () => undefined;
  const late = new Promise<unknown>((resolve) => {
    answer = resolve;
  });
  open('/staff-side?to=%2Ftoday', {
    '/api/instance': [harbour, harbour, late],
    '/api/v1/me': [held, held, done],
    '/api/v1/auth/authenticator/start': started,
    '/api/v1/auth/authenticator/confirm': { codes: ['aaaa-1111'] },
  });
  await press('Add an authenticator app');
  await type('Code from the app', '123456');
  await press('Turn it on');
  expect(await screen.findByRole('link', { name: 'Clients' })).toBeTruthy();
  expect(screen.queryByRole('button', { name: 'Go on' })).toBeNull();
  answer(harbour);
  expect(await screen.findByText('aaaa-1111')).toBeTruthy();
});

it('shows the on state when the first factor sends no codes', async () => {
  const on = { ...done, second_ways: ['authenticator' as const] };
  open('/staff-side?to=%2Ftoday', {
    '/api/v1/me': [held, held, on],
    '/api/v1/auth/authenticator/start': started,
    '/api/v1/auth/authenticator/confirm': { codes: [] },
  });
  await press('Add an authenticator app');
  await type('Code from the app', '123456');
  await press('Turn it on');
  expect(await screen.findByText('Your second factor is on.')).toBeTruthy();
  expect(screen.queryByText('I have kept them')).toBeNull();
});

it('offers a passkey before the app when this device can make one', async () => {
  const made = { client_data: 'a', authenticator_data: 'b', public_key: 'c' };
  const passkeys = { ...noPasskeys, works: true, make: () => Promise.resolve(made) };
  const sent = open(
    '/staff-side?to=%2Ftoday',
    {
      '/api/v1/me': held,
      '/api/v1/auth/passkeys/start': { challenge_id: 'cha_1' },
      '/api/v1/auth/passkeys/finish': { codes: ['cccc-3333'] },
    },
    { passkeys },
  );
  expect(
    (await screen.findAllByRole('heading', { level: 2 })).map((one) => one.textContent),
  ).toEqual(['Passkeys', 'Authenticator app']);
  await type('What to call this device', 'My phone');
  await press('Add a passkey');
  expect(await screen.findByText('cccc-3333')).toBeTruthy();
  expect(sent.map(({ input }) => input)).toEqual([
    {},
    { challenge_id: 'cha_1', label: 'My phone', ...made },
  ]);
});

it('asks for the code of a factor they have, then leads on without another press', async () => {
  const sent = open('/staff-side?to=%2Ftoday', {
    '/api/v1/me': [withFactor, done],
    '/api/v1/auth/second-step/start': second,
    '/api/v1/auth/second-step/finish': signedIn,
  });
  expect(
    await screen.findByText('You work here, so one more step opens the staff side.'),
  ).toBeTruthy();
  await type('Code from your authenticator app', '123456');
  await press('Continue');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({
    challenge_id: 'cha_2',
    proof: { type: 'authenticator', code: '123456' },
    client: 'web',
  });
});

it('goes on without a factor when Later is pressed', async () => {
  open('/staff-side?to=%2Ftoday', {
    '/api/v1/me': withFactor,
    '/api/v1/auth/second-step/start': second,
  });
  await press('Later');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
});

it('leads to the start for a to of another site', async () => {
  const to = new URLSearchParams({ to: 'https://evil.example/steal' }).toString();
  open(`/staff-side?${to}`, {
    '/api/v1/me': withFactor,
    '/api/v1/auth/second-step/start': second,
  });
  await press('Later');
  expect(await screen.findByRole('heading', { name: 'Harbour Yoga' })).toBeTruthy();
});

it('shows the sign-in to a visitor', async () => {
  open('/staff-side?to=%2Ftoday', {});
  expect(await screen.findByLabelText('Email')).toBeTruthy();
  expect(await screen.findByRole('button', { name: 'Email me a code' })).toBeTruthy();
});

it('says so when the second factor is already on, and goes on', async () => {
  open('/staff-side?to=%2Ftoday', { '/api/v1/me': done });
  expect(await screen.findByText('Your second factor is on.')).toBeTruthy();
  const link = await screen.findByRole('link', {
    name: 'Make new recovery codes in your account',
  });
  expect(link.getAttribute('href')).toBe('/account');
  expect(screen.queryByRole('button', { name: 'Later' })).toBeNull();
  await press('Go on');
  expect(await screen.findByRole('heading', { name: 'Today' })).toBeTruthy();
});
