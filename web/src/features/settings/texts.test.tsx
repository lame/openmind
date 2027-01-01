// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const permissions = [{ permission: 'connections.edit', studio_id: null }];
const sender = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour LLC',
  account: null,
};
const account = {
  connection_id: 'con_1',
  state: 'working',
  registration: 'waiting',
  hears: false,
  answers_at: 'https://studio.example/hooks/texts/mer_1.x',
  monthly_parts: 1000,
  used_parts: 12,
  checked_at: '2027-01-05T14:00:00Z',
};
const office = (items: unknown[]) => ({
  '/api/v1/me': { ...ana, permissions },
  '/api/v1/text-accounts': { items },
});
const send = async () => {
  const dialog = await screen.findByRole('dialog');
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
};

const DIGITS = '0123456789abcdef'.repeat(2);

it('connects the account of Twilio', async () => {
  const sent = open('/settings/texts', {
    ...office([sender]),
    '/api/v1/text-accounts/connect': {},
  });
  await press('Connect Twilio');
  await send();
  expect(sent.some(({ path }) => path.endsWith('/connect'))).toBe(false);
  await type('Account SID', `AC${DIGITS}`);
  await type('API key SID', `SK${DIGITS}`);
  await type('Secret of the API key', 's3cret');
  await type('Messaging service SID', `MG${DIGITS}`);
  await send();
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      merchant_id: 'mer_1',
      account: `AC${DIGITS}`,
      key: `SK${DIGITS}`,
      secret: 's3cret',
      service: `MG${DIGITS}`,
    });
  });
});

it('shows how it stands and what is still to do', async () => {
  const sent = open('/settings/texts', {
    ...office([{ ...sender, account }]),
    '/api/v1/text-accounts/check': {},
    '/api/v1/text-accounts/limit': {},
  });
  expect(await screen.findByText(/Waiting for the phone companies/)).toBeTruthy();
  expect(screen.getByText(account.answers_at)).toBeTruthy();
  expect(screen.getByText(/12 of 1,000 parts/)).toBeTruthy();
  await press('Check again');
  await waitFor(() => {
    expect(sent.some(({ path }) => path.endsWith('/check'))).toBe(true);
  });
  await press('Change the limit');
  await type('The most parts in a month', '0');
  await send();
  await waitFor(() => {
    expect(sent.find(({ path }) => path.endsWith('/limit'))?.input).toEqual({
      connection_id: 'con_1',
      monthly_parts: 0,
    });
  });
});

it('says that the keys are refused, and disconnects', async () => {
  const refused = { ...account, state: 'needs_sign_in', hears: true };
  const sent = open('/settings/texts', {
    ...office([{ ...sender, account: refused }]),
    '/api/v1/text-accounts/disconnect': {},
  });
  expect(await screen.findByText(/Twilio refuses the keys/)).toBeTruthy();
  expect(screen.queryByText(account.answers_at)).toBeNull();
  await press('Disconnect');
  await send();
  await waitFor(() => {
    expect(sent.find(({ path }) => path.endsWith('/disconnect'))?.input).toEqual({
      connection_id: 'con_1',
    });
  });
});
