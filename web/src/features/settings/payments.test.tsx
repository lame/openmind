// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const permissions = [{ permission: 'connections.edit', studio_id: null }];
const seller = {
  merchant_id: 'mer_1',
  merchant_name: 'Harbour LLC',
  account: null,
};
const office = {
  '/api/v1/me': { ...ana, permissions },
  '/api/v1/card-accounts': { items: [seller] },
};

it('connects the account of Stripe', async () => {
  const sent = open('/settings/payments', {
    ...office,
    '/api/v1/card-accounts/connect': {},
  });
  expect(await screen.findByText('Not connected')).toBeTruthy();
  await press('Connect Stripe');
  const dialog = await screen.findByRole('dialog');
  await type('Restricted key', 'rk_test_1');
  await type('Publishable key', 'pk_test_1');
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      merchant_id: 'mer_1',
      secret_key: 'rk_test_1',
      public_key: 'pk_test_1',
    });
  });
});

it('says what is wrong with an account, and disconnects it', async () => {
  const account = {
    connection_id: 'con_1',
    money: 'test',
    state: 'needs_sign_in',
  };
  const sent = open('/settings/payments', {
    ...office,
    '/api/v1/card-accounts': { items: [{ ...seller, account }] },
    '/api/v1/card-accounts/disconnect': {},
  });
  expect(await screen.findByText(/Stripe refuses the key/)).toBeTruthy();
  expect(screen.getByText(/No real money moves/)).toBeTruthy();
  await press('Disconnect');
  const dialog = await screen.findByRole('dialog');
  fireEvent.click(await screen.findByLabelText(/will never work again/));
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      connection_id: 'con_1',
      even_if_open: true,
    });
  });
});
