// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const value = (
  place: Schemas['VariablePlace'],
  text: string | null,
  works = true,
): Schemas['VariableValue'] => ({
  place,
  value: text,
  works,
  changed_at: '2027-01-01T12:00:00Z',
  changed_by: 'Ana Diaz',
});
const twelve = { of: 'deployment', name: 'pr-12' } as const;
const all: Schemas['Variables'] = {
  is_test: false,
  items: [
    {
      name: 'EMAIL_FROM',
      is_secret: false,
      given: { value: 'given@example.com' },
      values: [value({ of: 'test' }, 'test@example.com'), value(twelve, 'twelve@example.com')],
    },
    { name: 'MARKETING_FROM', is_secret: false, values: [value({ of: 'live' }, null, false)] },
    { name: 'RESEND_KEY', is_secret: true, values: [value({ of: 'live' }, null)] },
  ],
  deployments: [
    { name: 'pr-12', seen_at: '2027-01-02T12:00:00Z' },
    { name: 'pr-13', seen_at: null },
  ],
};
const office = {
  '/api/v1/me': { ...ana, permissions: [{ permission: 'connections.edit', studio_id: null }] },
  '/api/v1/variables': all,
};
const rowOf = async (name: string) =>
  within((await screen.findByText(name)).closest('li') ?? document.body);
const send = async () => {
  const dialog = await screen.findByRole('dialog');
  fireEvent.submit(dialog.querySelector('form') ?? dialog);
};

it('shows for what is live where each value comes from, and no secret', async () => {
  open('/settings/variables', office);
  const address = await rowOf('EMAIL_FROM');
  expect(address.getByText('From Cloudflare')).toBeTruthy();
  expect(address.getByText('given@example.com')).toBeTruthy();
  expect((await rowOf('MARKETING_FROM')).getByText('Set it again')).toBeTruthy();
  const key = await rowOf('RESEND_KEY');
  expect(key.getByText('Set here')).toBeTruthy();
  expect(key.getByText(/never shown again/)).toBeTruthy();
  expect(key.getByText(/Set by Ana Diaz/)).toBeTruthy();
});

it('sets a value for one test deployment that did not ask yet', async () => {
  const sent = open('/settings/variables?for=test', {
    ...office,
    '/api/v1/variables/save': {},
  });
  await press('Set values for another one');
  await type('Name', 'my branch');
  await send();
  expect(await screen.findByText('This does not fit here.')).toBeTruthy();
  await type('Name', 'PR-14');
  await send();
  const address = await rowOf('EMAIL_FROM');
  await waitFor(() => {
    expect(address.getByText('From all tests')).toBeTruthy();
  });
  await press('Set RESEND_KEY');
  const field = await screen.findByLabelText('Value');
  expect(field.getAttribute('type')).toBe('password');
  await type('Value', 're_test');
  await send();
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({
      name: 'RESEND_KEY',
      place: { of: 'deployment', name: 'pr-14' },
      value: 're_test',
    });
  });
});

it('removes a value of a test deployment, and forgets it', async () => {
  const sent = open('/settings/variables?for=test/pr-12', {
    ...office,
    '/api/v1/variables/remove': {},
    '/api/v1/variables/deployments/forget': {},
  });
  await press('Remove EMAIL_FROM');
  expect(await screen.findByText(/for all tests counts here again/)).toBeTruthy();
  await send();
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ name: 'EMAIL_FROM', place: twelve });
    expect(screen.queryByRole('dialog')).toBeNull();
  });
  await press('Forget this deployment');
  await send();
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ name: 'pr-12' });
  });
});

it('shows the key for tests once', async () => {
  open('/settings/variables?for=test', {
    ...office,
    '/api/v1/variables/test-key/make': { key: 'the-new-key' },
  });
  expect(await screen.findByText(/There is none yet/)).toBeTruthy();
  await press('Make the key');
  await send();
  expect(await screen.findByText('the-new-key')).toBeTruthy();
  expect(screen.getByText(/base-config secret put TEST_KEY/)).toBeTruthy();
  await press('Done');
  expect(screen.queryByText('the-new-key')).toBeNull();
});

it('lets nobody change anything in a test deployment', async () => {
  const items = all.items.map((item) => ({ ...item, values: [] }));
  open('/settings/variables', { ...office, '/api/v1/variables': { ...all, is_test: true, items } });
  expect(await screen.findByText('This is a test deployment')).toBeTruthy();
  expect(screen.getByText('given@example.com')).toBeTruthy();
  expect(screen.queryByRole('button', { name: /EMAIL_FROM/ })).toBeNull();
});
