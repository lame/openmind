// @vitest-environment happy-dom
import { cleanup, fireEvent, screen, waitFor } from '@testing-library/react';
import { afterEach, expect, it } from 'vitest';
import type { Schemas } from '../../api/client.ts';
import { ana, open, press, type } from '../../testing/screen.tsx';

afterEach(cleanup);

const grant = (number: number, person: string): Schemas['GrantInfo'] => ({
  api_grant_id: `grt_${String(number)}`,
  program: `Helper ${String(number)}`,
  is_key: false,
  person_id: person,
  person_name: 'Bo Eng',
  scopes: ['draft'],
  granted_at: '2027-01-01T12:00:00Z',
  last_used_at: null,
  expires_at: '2027-04-01T12:00:00Z',
});
const boss: Schemas['Me'] = {
  ...ana,
  permissions: [{ permission: 'company.edit', studio_id: null }],
};
const answers = {
  '/api/v1/me': boss,
  '/api/v1/agents/grants': {
    items: [grant(1, 'per_1'), grant(2, 'per_2')],
    scopes: ['read_public', 'draft'],
    address: 'https://studio.example/mcp',
  },
  '/api/v1/agents/grants/stop-all': {},
  '/api/v1/agents/programs': {
    items: [{ client_id: 'apc_1', name: 'Ours', redirect_uris: ['https://ours.example/back'] }],
  },
};

it('shows a person their own programs, and stops them', async () => {
  const sent = open('/account', answers);
  expect(await screen.findByText('Helper 1')).toBeTruthy();
  expect(screen.queryByText(/Helper 2/)).toBeNull();
  expect(screen.getByText(/https:\/\/studio.example\/mcp/)).toBeTruthy();
  await press('Stop them all');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ everyone: false });
  });
});

it('shows who runs the company those of everyone', async () => {
  const sent = open('/settings/programs', answers);
  expect(await screen.findByText('Helper 2 · Bo Eng')).toBeTruthy();
  expect(await screen.findByText('Client ID: apc_1')).toBeTruthy();
  await press('Stop them all');
  await waitFor(() => {
    expect(sent.at(-1)?.input).toEqual({ everyone: true });
  });
});

it('shows a new key once', async () => {
  const made = { api_grant_id: 'grt_3', key: 'omk.secret' };
  const sent = open('/settings/programs', { ...answers, '/api/v1/agents/keys/create': made });
  await press('Make a key');
  await type('Name', 'Our website');
  fireEvent.click(screen.getByLabelText('Read what everyone can see'));
  fireEvent.submit(screen.getByLabelText('Name'));
  expect(await screen.findByText('omk.secret')).toBeTruthy();
  expect(sent.at(-1)?.input).toEqual({ name: 'Our website', scopes: ['read_public'], days: 90 });
  await press('Done');
  expect(screen.queryByText('omk.secret')).toBeNull();
});
