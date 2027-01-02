// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it, vi } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { manager } from '../../testing/harbour-week.ts';
import {
  alertText,
  ana,
  harbour,
  keeper,
  LOST,
  noPasskeys,
  open,
  press,
  refused,
  type,
} from '../../testing/screen.tsx';
import { cameFrom, KEPT } from './sign-in.tsx';

afterEach(cleanup);

const signedIn = { type: 'signed_in', person_id: 'per_1', needs_name: false };
const ask: Schemas['PasskeyAsk'] = { challenge: 'AAAA', site: 'x.example', credential_ids: [] };
const second = {
  type: 'second_step',
  challenge_id: 'cha_2',
  ways: ['authenticator', 'recovery_code'],
};
const proof = { credential_id: 'a', client_data: 'b', authenticator_data: 'c', signature: 'd' };
const owner: Schemas['Me'] = { ...ana, roles: [{ role: { type: 'named', role: 'owner' } }] };

const atHome = () => screen.findByRole('heading', { name: 'Harbour Yoga' });

async function withPassword() {
  await press('Use a password');
  await type('Email', 'ana@example.com');
  await type('Password', 'two long words');
  await press('Continue');
}

it('signs in with a code by email', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/email/start': { challenge_id: 'cha_1', minutes: 10 },
    '/api/v1/auth/email/finish': [refused('wrong_code'), signedIn],
  });
  await type('Email', 'ana@example.com');
  await press('Email me a code');
  expect((await screen.findByRole('status')).textContent).toContain('10 minutes');
  await type('Code', '1234 5678');
  await press('Continue');
  expect(await alertText()).toBe('That is not the right code.');
  await press('Continue');
  await atHome();
  expect(sent.map(({ input }) => input)[0]).toEqual({ email: 'ana@example.com', language: 'en' });
  expect(sent[1]?.input).toEqual({ challenge_id: 'cha_1', code: '1234 5678', client: 'web' });
  // Another press is another request.
  expect(sent[1]?.key).not.toBe(sent[2]?.key);
});

it('leads the staff to their start, unless they came for something else', async () => {
  const answers = {
    '/api/v1/me': manager,
    '/api/v1/auth/password/sign-in': signedIn,
  };
  open('/sign-in', answers);
  await withPassword();
  expect(await screen.findByRole('heading', { name: 'Home' })).toBeTruthy();
  cleanup();
  open('/sign-in?to=%2Faccount', answers);
  await withPassword();
  expect(await screen.findByRole('heading', { name: 'Your account' })).toBeTruthy();
});

it('asks someone new for their name', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/password/sign-in': { ...signedIn, needs_name: true },
    '/api/v1/me/update': {},
  });
  await press('Use a password');
  await type('Email', 'ana@example.com');
  await type('Password', ' two words ');
  await press('Continue');
  await type('First name', 'Ana');
  await press('Continue');
  await atHome();
  expect(sent[0]?.input).toMatchObject({ password: ' two words ' });
  expect(sent[1]?.input).toEqual({ given_name: 'Ana', family_name: '' });
});

it('asks someone new whether they want news by email, and takes no yes for granted', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/password/sign-in': { ...signedIn, needs_name: true },
    '/api/v1/me/consents/set': {},
    '/api/v1/me/update': {},
  });
  await withPassword();
  await type('First name', 'Ana');
  const tick = await screen.findByLabelText<HTMLInputElement>('Send me news and offers by email');
  expect(tick.checked).toBe(false);
  fireEvent.click(tick);
  await press('Continue');
  await atHome();
  expect(sent.slice(1).map(({ input }) => input)).toEqual([
    { marketing_email: true },
    { given_name: 'Ana', family_name: '' },
  ]);
});

it('takes back a yes when the box is empty at the next try', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/password/sign-in': { ...signedIn, needs_name: true },
    '/api/v1/me/consents/set': {},
    '/api/v1/me/update': [
      refused('wrong_fields', [{ field: 'given_name', code: 'wrong_form' }]),
      {},
    ],
  });
  await withPassword();
  const tick = await screen.findByLabelText('Send me news and offers by email');
  fireEvent.click(tick);
  await type('First name', 'A');
  await press('Continue');
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  fireEvent.click(tick);
  await type('First name', 'Ana');
  await press('Continue');
  await atHome();
  const said = sent.filter(({ path }) => path === '/api/v1/me/consents/set');
  expect(said.map(({ input }) => input)).toEqual([
    { marketing_email: true },
    { marketing_email: false },
  ]);
});

it('says what is no code and no email address before it is sent', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/email/start': { challenge_id: 'cha_1', minutes: 10 },
  });
  await type('Email', 'bea@example');
  await press('Email me a code');
  expect(await screen.findByText(/email address looks like/)).toBeTruthy();
  await type('Email', 'bea@example.com');
  await press('Email me a code');
  await type('Code', '1234 567');
  await press('Continue');
  expect(await screen.findByText('The code from the email has 8 digits.')).toBeTruthy();
  await type('Code', '1234 5678');
  expect(screen.queryByText('The code from the email has 8 digits.')).toBeNull();
  expect(sent).toHaveLength(1);
});

it('forgets what was wrong with one kind of code when someone takes the other', async () => {
  open('/sign-in', { '/api/v1/auth/password/sign-in': second });
  await withPassword();
  await type('Code from your authenticator app', '123');
  await press('Continue');
  expect(await screen.findByText('The code from the app has 6 digits.')).toBeTruthy();
  await press('I do not have it here');
  expect(await screen.findByLabelText('Recovery code')).toBeTruthy();
  expect(screen.queryByText('The code from the app has 6 digits.')).toBeNull();
});

it('leaves what was wrong with one way behind, and goes on in the field of the other', async () => {
  open('/sign-in', {
    '/api/v1/auth/password/sign-in': second,
    '/api/v1/auth/second-step/finish': refused('wrong_code'),
  });
  await withPassword();
  await type('Code from your authenticator app', '123456');
  await press('Continue');
  expect(await screen.findByRole('alert')).toBeTruthy();
  await press('I do not have it here');
  expect(document.activeElement).toBe(await screen.findByLabelText('Recovery code'));
  expect(screen.queryByRole('alert')).toBeNull();
});

it('asks for the second step, by app or by recovery code', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/password/sign-in': second,
    '/api/v1/auth/second-step/finish': signedIn,
  });
  await withPassword();
  expect(await screen.findByLabelText('Code from your authenticator app')).toBeTruthy();
  await press('I do not have it here');
  await type('Recovery code', 'abcd-efgh-2345-wxyz');
  await press('Continue');
  await atHome();
  expect(sent[1]?.input).toEqual({
    challenge_id: 'cha_2',
    proof: { type: 'recovery_code', code: 'abcd-efgh-2345-wxyz' },
    client: 'web',
  });
});

it('signs in with a passkey, and says so when it was closed', async () => {
  const use = vi.fn().mockResolvedValueOnce(null).mockResolvedValue(proof);
  const passkeys = { ...noPasskeys, works: true, use };
  const answers = {
    '/api/v1/auth/passkey/start': { challenge_id: 'cha_3', passkey: ask },
    '/api/v1/auth/passkey/finish': { person_id: 'per_1', needs_name: false },
  };
  const sent = open('/sign-in', answers, { passkeys });
  await press('Use a passkey');
  expect(await alertText()).toContain('No passkey was used');
  await press('Use a passkey');
  await atHome();
  expect(sent.at(-1)?.input).toEqual({ challenge_id: 'cha_3', passkey: proof, client: 'web' });
});

it('takes the passkey that the browser offers with the email address', async () => {
  const offer = vi.fn().mockResolvedValue(proof);
  const passkeys = { ...noPasskeys, works: true, canOffer: () => Promise.resolve(true), offer };
  const answers = {
    '/api/v1/auth/passkey/start': { challenge_id: 'cha_3', passkey: ask },
    '/api/v1/auth/passkey/finish': { person_id: 'per_1', needs_name: false },
  };
  const sent = open('/sign-in', answers, { passkeys });
  await atHome();
  expect(sent.at(-1)?.input).toEqual({ challenge_id: 'cha_3', passkey: proof, client: 'web' });
});

it('offers a passkey again once the button was closed, and stops with the page', async () => {
  const ends: AbortSignal[] = [];
  const offer = (_: unknown, until: AbortSignal) => {
    ends.push(until);
    return new Promise<null>(() => undefined);
  };
  const passkeys = { ...noPasskeys, works: true, canOffer: () => Promise.resolve(true), offer };
  open(
    '/sign-in',
    { '/api/v1/auth/passkey/start': { challenge_id: 'cha_3', passkey: ask } },
    { passkeys },
  );
  await waitFor(() => {
    expect(ends).toHaveLength(1);
  });
  await press('Use a passkey');
  await waitFor(() => {
    expect(ends.map(({ aborted }) => aborted)).toEqual([true, false]);
  });
  await press('Use a password');
  expect(ends.at(-1)?.aborted).toBe(true);
});

it('shows what was typed as a password to whoever asks', async () => {
  open('/sign-in', {});
  await press('Use a password');
  const field = await screen.findByLabelText('Password');
  expect(field.getAttribute('type')).toBe('password');
  await press('Show what I typed');
  expect(field.getAttribute('type')).toBe('text');
});

it('goes to another service and comes back', async () => {
  const kept = keeper();
  const leave = vi.fn();
  const start = {
    challenge_id: 'cha_4',
    address: 'https://accounts.example/go',
    browser_secret: 'hidden',
  };
  const instance = { ...harbour, sign_in_with: [{ provider: 'google', name: 'Google' }] };
  const answers = {
    '/api/instance': instance,
    '/api/v1/auth/outside/start': start,
    '/api/v1/auth/outside/finish': signedIn,
  };
  open('/sign-in', answers, { kept, leave });
  await press('Continue with Google');
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('https://accounts.example/go');
  });
  cleanup();
  const sent = open('/sign-in/return#state=cha_4&code=123', answers, { kept });
  await atHome();
  expect(sent.map(({ input }) => input)).toEqual([
    { challenge_id: 'cha_4', browser_secret: 'hidden', code: '123', client: 'web' },
  ]);
});

it('asks for the name of someone who comes back from outside for the first time', async () => {
  const kept = keeper();
  kept.put(KEPT, 'hidden');
  open(
    '/sign-in/return#state=cha_4&code=123',
    { '/api/v1/auth/outside/finish': { ...signedIn, needs_name: true } },
    { kept },
  );
  expect(await screen.findByLabelText('First name')).toBeTruthy();
});

it('does not finish a sign-in that this browser did not begin', async () => {
  const sent = open('/sign-in/return#state=cha_4&code=123', {});
  expect(await alertText()).toBe('That did not work. Please start again.');
  expect(sent).toEqual([]);
});

it('sends the same key again after a lost connection', async () => {
  const sent = open('/sign-in', {
    '/api/v1/auth/email/start': [LOST, { challenge_id: 'cha_1', minutes: 10 }],
  });
  await type('Email', 'ana@example.com');
  await press('Email me a code');
  expect(await alertText()).toContain('no connection');
  await press('Email me a code');
  await screen.findByLabelText('Code');
  expect(sent[0]?.key).toBe(sent[1]?.key);
});

it('asks who someone is before a serious step, then goes on with it', async () => {
  const sent = open('/account', {
    '/api/v1/me': owner,
    '/api/v1/auth/password/set': [refused('needs_fresh_sign_in'), {}],
    '/api/v1/auth/second-step/start': { challenge_id: 'cha_5', ways: ['authenticator'] },
    '/api/v1/auth/second-step/finish': signedIn,
  });
  await type('New password', 'a short sentence');
  await press('Set a password');
  await type('Code from your authenticator app', '123456');
  await press('Continue');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  expect(sent.map(({ path }) => path.replace('/api/v1/auth/', ''))).toEqual([
    'password/set',
    'second-step/start',
    'second-step/finish',
    'password/set',
  ]);
  expect(screen.queryByRole('dialog')).toBeNull();
});

it('tells staff to add a second step when they have none', async () => {
  open('/account', {
    '/api/v1/me': owner,
    '/api/v1/auth/password/set': refused('needs_strong_sign_in'),
    '/api/v1/auth/second-step/start': refused('not_found'),
  });
  await type('New password', 'three blue teapots');
  await press('Set a password');
  expect(await screen.findByText(/Staff need a second step/)).toBeTruthy();
  await press('Cancel');
  expect(await alertText()).toContain('You can add one in your account');
});

it('asks for the second step when an action says a second factor is missing, and keeps the key', async () => {
  const sent = open('/account', {
    '/api/v1/me': owner,
    '/api/v1/auth/password/set': [refused('needs_second_factor'), {}],
    '/api/v1/auth/second-step/start': { challenge_id: 'cha_6', ways: ['authenticator'] },
    '/api/v1/auth/second-step/finish': signedIn,
  });
  await type('New password', 'a short sentence');
  await press('Set a password');
  await type('Code from your authenticator app', '123456');
  await press('Continue');
  expect(await screen.findByText('Saved.')).toBeTruthy();
  const set = sent.filter(({ path }) => path === '/api/v1/auth/password/set');
  expect(set).toHaveLength(2);
  expect(set[0]?.key).toBe(set[1]?.key);
});

it('treats someone held back by a second factor as staff and leads to the staff side', async () => {
  const held = { ...ana, needs_second_factor: true };
  open('/account', {
    '/api/v1/me': held,
    '/api/v1/auth/password/set': refused('needs_strong_sign_in'),
    '/api/v1/auth/second-step/start': refused('not_found'),
  });
  await type('New password', 'three blue teapots');
  await press('Set a password');
  expect(await screen.findByText(/Staff need a second step/)).toBeTruthy();
  await press('Add one now');
  expect(await screen.findByRole('heading', { name: 'Staff side' })).toBeTruthy();
});

it('goes on where someone was before, and never to another site', async () => {
  const here = 'https://studio.example';
  const from = (to: string) => cameFrom(`?${new URLSearchParams({ to }).toString()}`, here);
  expect(from('/prices?studio=stu_1')).toBe('/prices?studio=stu_1');
  for (const other of [
    '//evil.example',
    '/\\evil.example',
    'https://evil.example/',
    'javascript:1',
  ]) {
    expect(from(other), other).toBe('/');
  }
  expect(cameFrom('', here)).toBe('/');
  const leave = vi.fn();
  open('/sign-in?to=%2Fpay%2Ford_1', { '/api/v1/auth/password/sign-in': signedIn }, { leave });
  await withPassword();
  // The page to pay in has to be loaded anew.
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/pay/ord_1');
  });
});

it('loads the page with the videos anew after a sign-in, because of its own rules', async () => {
  const leave = vi.fn();
  open('/sign-in?to=%2Fvideos%2Fmanage', { '/api/v1/auth/password/sign-in': signedIn }, { leave });
  await withPassword();
  // The player is refused otherwise, so it has to be loaded anew.
  await waitFor(() => {
    expect(leave).toHaveBeenCalledWith('/videos/manage');
  });
});
