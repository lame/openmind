// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { alertText, ana, keeper, open, press, refused } from '../../testing/screen.tsx';

afterEach(cleanup);

const permissions = [{ permission: 'connections.edit', studio_id: null }];
const calendar: Schemas['AppInfo'] = {
  app: 'google_calendar',
  name: 'Google Calendar',
  provider: 'google',
  provider_name: 'Google',
  registered: true,
  takes_key: false,
};
const connection: Schemas['ConnectionInfo'] = {
  connection_id: 'con_1',
  account: 'studio@example.com',
  state: 'working',
  last_ok_at: '2027-01-05T14:00:00Z',
  newer_version: false,
};
const office = (info: Schemas['AppInfo']) => ({
  '/api/v1/me': { ...ana, permissions },
  '/api/v1/connections': {
    items: [info],
    is_test: false,
    return_address: 'https://studio.example/connections/return',
  },
});
const PAGE = '/settings/connections';
const BACK = '/connections/return#state=cha_1&code=4/abc';

const comes = (answers: Record<string, unknown>, address = BACK) => {
  const kept = keeper();
  kept.put('connect-app', 'only-here');
  return open(address, { ...office(calendar), ...answers }, { kept });
};

it('goes to the provider with one press, and keeps the secret in this tab', async () => {
  const left: string[] = [];
  const kept = keeper();
  const started = { challenge_id: 'cha_1', address: 'https://g.example/', browser_secret: 's' };
  const answers = { ...office(calendar), '/api/v1/connections/start': started };
  const sent = open(PAGE, answers, { kept, leave: (address) => left.push(address) });
  await press('Connect Google Calendar');
  await waitFor(() => {
    expect(left).toEqual(['https://g.example/']);
  });
  expect(sent.at(-1)?.input).toEqual({ apps: ['google_calendar'] });
  expect(kept.take('connect-app')).toBe('s');
});

it('finishes the connection when the person comes back', async () => {
  const sent = comes({ '/api/v1/connections/finish': { apps: ['google_calendar'] } });
  expect(await screen.findByText(/Your open classes/)).toBeTruthy();
  expect(sent.filter(({ path }) => path.endsWith('/finish')).map(({ input }) => input)).toEqual([
    { challenge_id: 'cha_1', browser_secret: 'only-here', code: '4/abc' },
  ]);
});

it('takes a code from the question too, for providers that send it there', async () => {
  const sent = comes(
    { '/api/v1/connections/finish': { apps: [] } },
    '/connections/return?state=cha_1&code=abc',
  );
  await waitFor(() => {
    expect(sent.at(-1)?.input).toMatchObject({ code: 'abc' });
  });
});

it('says why nothing was connected', async () => {
  comes({}, '/connections/return#state=cha_1&error=access_denied');
  expect(await alertText()).toMatch(/did not say yes/);
  cleanup();
  comes({ '/api/v1/connections/finish': refused('code_over') });
  expect(await alertText()).toMatch(/Start again/);
  cleanup();
  comes({ '/api/v1/connections/finish': refused('already_there') });
  expect(await alertText()).toMatch(/Disconnect it first/);
  cleanup();
  comes({ '/api/v1/connections/finish': refused('rights_not_given') });
  expect(await alertText()).toMatch(/box for this app was not ticked/);
  await press('To the connected apps');
  expect(await screen.findByText('Not connected')).toBeTruthy();
});

it('shows whose account it is, and disconnects it', async () => {
  const sent = open(PAGE, {
    ...office({ ...calendar, connection }),
    '/api/v1/connections/disconnect': {},
  });
  expect(await screen.findByText('Connected to studio@example.com')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Connect/ })).toBeNull();
  await press('Disconnect Google Calendar');
  const dialog = await screen.findByRole('dialog');
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ connection_id: 'con_1' });
  });
});

it('asks to connect again only when a person is needed', async () => {
  const down = { ...connection, trouble: 'not_reached' } as const;
  open(PAGE, office({ ...calendar, connection: down }));
  expect(await screen.findByText(/We keep trying/)).toBeTruthy();
  expect(screen.getByText(/It last worked on Jan 5, 2027/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /again/ })).toBeNull();
  cleanup();
  const out = { ...connection, state: 'needs_sign_in', trouble: 'signed_out' } as const;
  open(PAGE, office({ ...calendar, connection: out }));
  expect(
    await screen.findByRole('button', { name: 'Connect again: Google Calendar' }),
  ).toBeTruthy();
  cleanup();
  open(PAGE, office({ ...calendar, connection: { ...connection, newer_version: true } }));
  expect(await screen.findByText(/can do more now/)).toBeTruthy();
  expect(screen.getByRole('button', { name: 'Connect again: Google Calendar' })).toBeTruthy();
});

it('says how to register an app where there is none', async () => {
  open(PAGE, office({ ...calendar, registered: false }));
  expect(await screen.findByText(/has to be registered with Google once/)).toBeTruthy();
  expect(screen.queryByRole('button', { name: /^Connect/ })).toBeNull();
  await press('How to register it');
  expect(await screen.findByText('https://studio.example/connections/return')).toBeTruthy();
  const enter = screen.getByRole('link', { name: 'Enter the ID and the secret' });
  expect(enter.getAttribute('href')).toBe('/settings/variables#GOOGLE_APP_ID');
});

it('takes a key where the provider has them, without an app of our own', async () => {
  const mailchimp: Schemas['AppInfo'] = {
    app: 'mailchimp',
    name: 'Mailchimp',
    provider: 'mailchimp',
    provider_name: 'Mailchimp',
    registered: false,
    takes_key: true,
  };
  const connected = { apps: ['mailchimp'] };
  const sent = open(PAGE, { ...office(mailchimp), '/api/v1/connections/key': connected });
  await press('Connect Mailchimp with a key');
  fireEvent.change(await screen.findByLabelText('API key'), { target: { value: '0123-us19' } });
  const dialog = await screen.findByRole('dialog');
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
  await waitFor(() => {
    const input = { app: 'mailchimp', key: '0123-us19' };
    expect(sent.find(({ path }) => path.endsWith('/key'))?.input).toEqual(input);
  });
});

it('says what a person can do about who was not taken', async () => {
  const mailchimp = { ...calendar, app: 'mailchimp', name: 'Mailchimp' } as const;
  open(PAGE, office({ ...mailchimp, connection: { ...connection, trouble: 'refused' } }));
  expect(await screen.findByText(/only come back through the sign-up form/)).toBeTruthy();
});
